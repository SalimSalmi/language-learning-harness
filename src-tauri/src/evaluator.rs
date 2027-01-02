//! The Evaluator: reads along with a Conversation after each Learner turn and makes Proposals and
//! signals, never Items (ADR 0005). Its write tools take surface text; this module resolves it to
//! Words, deduplicates it, and bounces malformed calls back with a reason the model can act on.

use crate::cards::{Kind, find_item, from_sql, new_id, norm, to_sql};
use crate::conversation::{Conversation, Role, tool};
use crate::error::{Error, Result};
use crate::langdata::{Entry, LangData};
use crate::llm::ModelRef;
use rusqlite::{Connection, params};
use genai::chat::{ChatOptions, ChatRequest, ChatResponse, Tool, ToolCall};
use serde::{Deserialize, Serialize};
use specta::Type;

/// One Evaluator run, judging the Learner message `message_id`. Kept across the retry.
pub struct Run {
    pub message_id: String,
    /// Cards already given a signal this turn, so a retry doesn't log them twice.
    signalled: std::collections::HashSet<String>,
}

impl Run {
    pub fn new(message_id: String) -> Run {
        Run { message_id, signalled: Default::default() }
    }
}

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProposalStatus {
    Pending,
    Accepted,
    Dismissed,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Proposal {
    pub id: String,
    /// The Learner message it was judged from.
    pub message_id: String,
    pub kind: Kind,
    /// Word: its headword. Sentence and Correction: the target text.
    pub text: String,
    /// Word: its gloss. Sentence and Correction: the English translation.
    pub english: String,
    /// Correction: the Learner's mistake, as they wrote it.
    pub original: Option<String>,
    pub status: ProposalStatus,
    /// The Item it became, once accepted.
    pub item_id: Option<String>,
}

/// What the Evaluator has made of a Conversation so far.
#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Proposals {
    /// Newest first.
    pub proposals: Vec<Proposal>,
    /// Learner messages whose run failed twice.
    pub not_evaluated: Vec<String>,
}

// Ported from the prototype's run.py (prototype/evaluator-behaviour), verified on a flash-class model.
const EVALUATOR: &str = "You are the evaluator in a {name} learning app (Learner level: {level}). You run silently after each
Learner turn in a role-play. You never talk to the Learner; you only call tools. When done, reply \"done\".

Judge ONLY the Learner's latest message. Earlier turns were already evaluated; read them for context only.
Act ONLY on clear evidence in this turn:
- `log_signal(text, card_direction, verdict)` for words in the Learner's deck (check with `search_deck`):
  - direction \"recognition\": the Learner clearly understood (verdict \"success\") or clearly misunderstood
    (\"fail\") a word the partner used. English asides like \"I think X means Y\" are evidence.
  - direction \"production\": the Learner used a deck word correctly (\"success\") or wrongly (\"fail\").
- `propose_word(text)` only for (a) a partner word the Learner clearly did not understand and that is not in the
  deck, or (b) the {name} word for English the Learner fell back on. Never propose words the partner merely used:
  if the Learner replied sensibly to a partner word, they understood it.
- `propose_correction(original, corrected, english)` for a grammar or word error in the Learner's {name}.
  If coach feedback is given for a mistake, use its `corrected` verbatim. `english` is the English meaning.
  An English word dropped into a {name} sentence is not an error by itself: propose the word (b), no correction.
- `propose_sentence(target, english)` when the Learner asked how to say something: the coach's `corrected` as
  `target`, plus `propose_word` for any word in it not in the deck. Never `propose_correction` for a help request.
Pass surface text exactly as written; the app lemmatises it. If a call is rejected, read why and fix or drop it.
Doing nothing is correct when there is no clear evidence.";

fn tools() -> Vec<Tool> {
    let log_signal = Tool::new("log_signal").with_description("Log a comprehension/use signal on a deck Word.").with_schema(serde_json::json!({
        "type": "object", "required": ["text", "card_direction", "verdict"], "properties": {
            "text": {"type": "string"},
            "card_direction": {"type": "string", "enum": ["recognition", "production"]},
            "verdict": {"type": "string", "enum": ["success", "fail"]},
        },
    }));
    vec![
        tool("get_messages", "Get transcript messages by index range (0 = first).", &[("start", "first index"), ("end", "last index, inclusive")]),
        tool("search_deck", "Find deck Items matching text.", &[("text", "word or phrase")]),
        tool("lookup_dictionary", "Look up a word or phrase in the dictionary.", &[("text", "word or phrase")]),
        tool("tokenise", "Split target-language text into words with lemmas.", &[("text", "text")]),
        tool("propose_word", "Propose adding a Word to the deck (Learner accepts later).", &[("text", "surface text of the word")]),
        tool(
            "propose_correction",
            "Propose a Correction card for a Learner mistake.",
            &[("original", "the Learner's text"), ("corrected", "corrected text"), ("english", "English meaning")],
        ),
        tool("propose_sentence", "Propose a Sentence card (Learner accepts later).", &[("target", "target-language sentence"), ("english", "English meaning")]),
        log_signal,
    ]
}

/// The Evaluator's call for the Learner message `message_id`: the Partner message before it, the
/// message, and the Coach's Feedback on it if any. The rest of the transcript is there to read.
pub fn request(conv: &Conversation, message_id: &str) -> Result<ChatRequest> {
    let Some(at) = conv.messages.iter().position(|m| m.id == message_id) else {
        return Err(Error::Invalid(format!("no message {message_id}")));
    };
    let partner = conv.messages[..at].iter().rev().find(|m| m.role == Role::Partner).map_or("", |m| m.text.as_str());
    let mut user = format!("Partner said: {partner}\nLearner wrote: {}", conv.messages[at].text);
    if let Some(f) = conv.messages.get(at + 1).filter(|m| m.role == Role::Feedback) {
        let answer = serde_json::json!({"corrected": f.text, "explanation_en": f.explanation});
        user += &format!("\nCoach feedback this turn: {answer}");
    }
    let n = conv.messages.len();
    user += &format!("\n(Transcript has {n} messages, indices 0-{}; the Learner's message is {at}.)", n - 1);
    let system = EVALUATOR.replace("{name}", crate::conversation::prompt_name(conv.language)).replace("{level}", &conv.level);
    Ok(ChatRequest::from_user(user).with_system(system).with_tools(tools()))
}

/// Temperatures are hardcoded per agent (spec §7): low, since it judges.
pub fn options() -> ChatOptions {
    ChatOptions::default().with_temperature(0.2).with_max_tokens(crate::conversation::MAX_TOKENS)
}

/// One Evaluator run, retried once if it fails. `call` is the model; writes validated before a
/// failure stay, and `run_tool` deduplicates what the retry repeats.
pub async fn evaluate<F: Future<Output = Result<ChatResponse>>>(
    mut call: impl FnMut(ChatRequest) -> F,
    model: &str,
    req: ChatRequest,
    mut run_tool: impl FnMut(&ToolCall) -> String,
) -> Result<()> {
    if crate::llm::tool_loop(&mut call, model, req.clone(), &mut run_tool).await.is_ok() {
        return Ok(());
    }
    crate::llm::tool_loop(call, model, req, run_tool).await.map(|_| ())
}

/// Records how a turn's run ended: evaluated, or "not evaluated" with the error. `model` is `None`
/// when no model was set up.
pub fn finish(conn: &Connection, message_id: &str, model: Option<&ModelRef>, outcome: &Result<()>, at: &str) -> Result<()> {
    conn.execute(
        "INSERT OR REPLACE INTO evaluation (message_id, evaluated, provider, model, error, finished_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            message_id,
            outcome.is_ok(),
            model.map(|m| m.provider.code()),
            model.map(|m| &m.model),
            outcome.as_ref().err().map(|e| e.to_string()),
            at
        ],
    )?;
    Ok(())
}

/// The Learner message the Evaluator should judge next: the latest, unless its run already ended.
pub fn to_evaluate(conn: &Connection, conv: &Conversation) -> Result<Option<String>> {
    let Some(m) = conv.messages.iter().rev().find(|m| m.role == Role::Learner) else { return Ok(None) };
    let done: bool = conn.query_row("SELECT EXISTS (SELECT 1 FROM evaluation WHERE message_id = ?1)", [&m.id], |r| r.get(0))?;
    Ok((!done).then(|| m.id.clone()))
}

fn bounce<T>(why: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(why.into()))
}

/// Runs one of the Evaluator's tools. A bad call comes back as "rejected: …", so the model can fix it.
pub fn run_tool(conn: &Connection, data: &LangData, conv: &Conversation, run: &mut Run, name: &str, args: &serde_json::Value, at: &str) -> String {
    let arg = |k: &str| {
        let v = args.get(k).and_then(|v| v.as_str()).map(str::trim).filter(|v| !v.is_empty());
        v.ok_or_else(|| Error::Invalid(format!("pass {k}")))
    };
    let out = match name {
        "lookup_dictionary" | "tokenise" | "get_messages" => return crate::conversation::coach_tool(data, conv, name, args),
        "search_deck" => arg("text").and_then(|t| search_deck(conn, data, conv, t)),
        "propose_word" => arg("text").and_then(|t| propose_word(conn, data, conv, run, t)),
        "propose_correction" => (|| {
            let (original, corrected, english) = (arg("original")?, arg("corrected")?, arg("english")?);
            if norm(Kind::Correction, original) == norm(Kind::Correction, corrected) {
                return bounce("original and corrected must differ");
            }
            insert(conn, conv, run, Kind::Correction, corrected, english, Some(original))
        })(),
        "propose_sentence" => (|| insert(conn, conv, run, Kind::Sentence, arg("target")?, arg("english")?, None))(),
        "log_signal" => (|| log_signal(conn, data, conv, run, arg("text")?, arg("card_direction")?, arg("verdict")?, at))(),
        _ => bounce(format!("unknown tool {name}")),
    };
    match out {
        Ok(s) => s,
        Err(e) => format!("rejected: {e}"),
    }
}

/// The dictionary entry a surface form stands for: the form itself, or the lemma of its one word
/// (a split separable verb counts as one).
fn entry_for(data: &LangData, text: &str) -> Result<Entry> {
    let mut found = data.lookup(text)?;
    if found.is_empty() {
        found = data.lookup(&text.to_lowercase())?;
    }
    if found.is_empty() {
        let lemmas: Vec<String> = data.tokenise(text)?.into_iter().filter_map(|s| s.lemmas.into_iter().next()).collect();
        match lemmas.first() {
            Some(l) if lemmas.iter().all(|x| x == l) => found = data.lookup(l)?,
            Some(_) => return bounce("pass one word at a time"),
            None => {}
        }
    }
    let Some(e) = found.into_iter().next() else {
        return bounce(format!("“{text}” isn't in the dictionary: pass the Target-language word as written"));
    };
    Ok(e)
}

/// Whether an Item that isn't deleted or a Proposal already covers `kind` + `key`. A pending Proposal
/// counts in any Conversation of the language, a dismissed one only in this Conversation.
fn check_new(conn: &Connection, conv: &Conversation, kind: Kind, key: &str) -> Result<()> {
    if live(conn, find_item(conn, conv.language, kind, key)?)?.is_some() {
        return bounce("already in the deck");
    }
    let proposed: bool = conn.query_row(
        "SELECT EXISTS (SELECT 1 FROM proposal p JOIN conversation c ON c.id = p.conversation_id
         WHERE c.language = ?1 AND p.kind = ?2 AND p.norm = ?3 AND (p.status = 'pending' OR p.conversation_id = ?4))",
        params![conv.language.code(), to_sql(kind), key, conv.id],
        |r| r.get(0),
    )?;
    if proposed {
        return bounce("already proposed");
    }
    Ok(())
}

fn insert(conn: &Connection, conv: &Conversation, run: &Run, kind: Kind, text: &str, english: &str, original: Option<&str>) -> Result<String> {
    let key = norm(kind, text);
    check_new(conn, conv, kind, &key)?;
    conn.execute(
        "INSERT INTO proposal (id, conversation_id, message_id, kind, text, english, original, norm) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![new_id(), conv.id, run.message_id, to_sql(kind), text, english, original, key],
    )?;
    Ok("ok".into())
}

fn propose_word(conn: &Connection, data: &LangData, conv: &Conversation, run: &Run, text: &str) -> Result<String> {
    let e = entry_for(data, text)?;
    insert(conn, conv, run, Kind::Word, &e.headword, &e.glosses.iter().take(3).cloned().collect::<Vec<_>>().join("; "), None)
}

/// A Word of the language that hasn't been deleted, by its surface form.
fn deck_word(conn: &Connection, data: &LangData, conv: &Conversation, text: &str) -> Result<Option<String>> {
    let Ok(e) = entry_for(data, text) else { return Ok(None) };
    live(conn, find_item(conn, conv.language, Kind::Word, &norm(Kind::Word, &e.headword))?)
}

/// The Item, unless it was deleted.
fn live(conn: &Connection, id: Option<String>) -> Result<Option<String>> {
    let Some(id) = id else { return Ok(None) };
    let deleted: bool = conn.query_row("SELECT deleted_at IS NOT NULL FROM item WHERE id = ?1", [&id], |r| r.get(0))?;
    Ok((!deleted).then_some(id))
}

/// The language of a Proposal's Conversation.
pub fn language_of(conn: &Connection, id: &str) -> Result<crate::settings::Language> {
    let code: String = conn.query_row(
        "SELECT c.language FROM proposal p JOIN conversation c ON c.id = p.conversation_id WHERE p.id = ?1",
        [id],
        |r| r.get(0),
    )?;
    Ok(crate::settings::Language::from_code(&code))
}

/// Words by lemma and Sentences and Corrections containing `text`, not deleted.
fn search_deck(conn: &Connection, data: &LangData, conv: &Conversation, text: &str) -> Result<String> {
    let word = deck_word(conn, data, conv, text)?;
    let mut stmt = conn.prepare(
        "SELECT kind, text, gloss FROM item WHERE language = ?1 AND deleted_at IS NULL
         AND (id = ?2 OR (kind != 'word' AND instr(text, ?3) > 0)) ORDER BY kind = 'word' DESC, id LIMIT 10",
    )?;
    let rows: Vec<serde_json::Value> = stmt
        .query_map(params![conv.language.code(), word, text], |r| {
            Ok(serde_json::json!({"kind": r.get::<_, String>(0)?, "text": r.get::<_, String>(1)?, "gloss": r.get::<_, String>(2)?}))
        })?
        .collect::<rusqlite::Result<_>>()?;
    Ok(if rows.is_empty() { "no matches".into() } else { serde_json::Value::from(rows).to_string() })
}

/// A comprehension (Recognition) or use (Production) signal on a deck Word. Logged, never scheduled.
#[allow(clippy::too_many_arguments)]
fn log_signal(conn: &Connection, data: &LangData, conv: &Conversation, run: &mut Run, text: &str, direction: &str, verdict: &str, at: &str) -> Result<String> {
    if !["recognition", "production"].contains(&direction) {
        return bounce("card_direction is recognition or production");
    }
    let outcome = match verdict {
        "success" => "pass",
        "fail" => "fail",
        _ => return bounce("verdict is success or fail"),
    };
    let Some(item) = deck_word(conn, data, conv, text)? else {
        return bounce(format!("“{text}” is not in the deck: signals are for deck Words only"));
    };
    let card: String = conn.query_row("SELECT id FROM card WHERE item_id = ?1 AND direction = ?2", [&item, direction], |r| r.get(0))?;
    if !run.signalled.insert(card.clone()) {
        return bounce("already logged a signal for that Word's card this turn");
    }
    conn.execute(
        "INSERT INTO review_log (id, card_id, reviewed_at, source, outcome) VALUES (?1, ?2, ?3, 'evaluator', ?4)",
        params![new_id(), card, at, outcome],
    )?;
    Ok("ok".into())
}

/// A pending Proposal's kind, text, English, original and language.
fn pending(conn: &Connection, id: &str) -> Result<(Kind, String, String, Option<String>, crate::settings::Language)> {
    let row = conn.query_row(
        "SELECT p.kind, p.text, p.english, p.original, c.language, p.status FROM proposal p JOIN conversation c ON c.id = p.conversation_id WHERE p.id = ?1",
        [id],
        |r| Ok((from_sql(0, r.get(0)?)?, r.get(1)?, r.get(2)?, r.get(3)?, crate::settings::Language::from_code(&r.get::<_, String>(4)?), from_sql::<ProposalStatus>(5, r.get(5)?)?)),
    )?;
    if row.5 != ProposalStatus::Pending {
        return Err(Error::Invalid("this Proposal was already accepted or dismissed".into()));
    }
    Ok((row.0, row.1, row.2, row.3, row.4))
}

/// Accepts a Proposal: only now does its Item exist, with Origin evaluator. Returns the Item's id.
pub fn accept(conn: &Connection, data: &LangData, id: &str) -> Result<String> {
    use crate::cards::{Origin, add_sentence, add_word};
    let (kind, text, english, original, language) = pending(conn, id)?;
    let tx = conn.unchecked_transaction()?;
    let item = match kind {
        Kind::Word => add_word(&tx, data, language, &text, Origin::Evaluator)?,
        _ => add_sentence(&tx, language, &text, &english, original.as_deref(), Origin::Evaluator)?,
    };
    tx.execute("UPDATE proposal SET status = 'accepted', item_id = ?2 WHERE id = ?1", [id, &item])?;
    tx.commit()?;
    Ok(item)
}

pub fn dismiss(conn: &Connection, id: &str) -> Result<()> {
    pending(conn, id)?;
    conn.execute("UPDATE proposal SET status = 'dismissed' WHERE id = ?1", [id])?;
    Ok(())
}

/// The Conversation's Proposals, newest first, and its turns marked "not evaluated".
pub fn proposals(conn: &Connection, conversation_id: &str) -> Result<Proposals> {
    let mut stmt = conn.prepare(
        "SELECT id, message_id, kind, text, english, original, status, item_id FROM proposal WHERE conversation_id = ?1 ORDER BY id DESC",
    )?;
    let proposals = stmt
        .query_map([conversation_id], |r| {
            Ok(Proposal {
                id: r.get(0)?,
                message_id: r.get(1)?,
                kind: from_sql(2, r.get(2)?)?,
                text: r.get(3)?,
                english: r.get(4)?,
                original: r.get(5)?,
                status: from_sql(6, r.get(6)?)?,
                item_id: r.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut stmt = conn.prepare(
        "SELECT e.message_id FROM evaluation e JOIN message m ON m.id = e.message_id WHERE m.conversation_id = ?1 AND NOT e.evaluated ORDER BY e.message_id",
    )?;
    let not_evaluated = stmt.query_map([conversation_id], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
    Ok(Proposals { proposals, not_evaluated })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conversation::{self, Scenario};
    use crate::settings::Language;
    use crate::{db, langdata, llm::Provider};
    use serde_json::json;

    const AT: &str = "2026-12-30T10:00:00+01:00";

    fn zh() -> LangData {
        langdata::fixture(
            Language::Zh,
            &[("伞", "umbrella"), ("茶", "tea"), ("我", "I"), ("没有", "not have"), ("特色菜", "speciality dish"), ("要", "to want")],
            &[],
            &[],
        )
    }

    /// A zh Conversation where the Learner has just written `learner`, with 茶 in the deck.
    fn turn(conn: &Connection, data: &LangData, partner: &str, learner: &str) -> (Conversation, Run) {
        crate::settings::set_level(conn, Language::Zh, "HSK 3.0 band 2").unwrap();
        crate::cards::add_word(conn, data, Language::Zh, "茶", crate::cards::Origin::Dictionary).unwrap();
        let scenario = Scenario { setting: "A restaurant.".into(), partner_role: "the waiter".into(), learner_role: "a customer".into(), goal: String::new() };
        let id = conversation::start(conn, Language::Zh, "Eating out", &scenario, AT).unwrap();
        let m = model();
        conversation::add_partner(conn, &id, partner, &m, AT).unwrap();
        conversation::add_learner(conn, &id, learner, AT).unwrap();
        let conv = conversation::get(conn, &id).unwrap();
        let message_id = conv.messages.last().unwrap().id.clone();
        (conv, Run::new(message_id))
    }

    fn model() -> ModelRef {
        ModelRef { provider: Provider::Google, model: "gemini-flash".into() }
    }

    #[test]
    fn a_proposed_word_is_resolved_to_its_headword_and_never_proposed_twice() {
        let conn = db::open_in_memory().unwrap();
        let data = zh();
        let (conv, mut run) = turn(&conn, &data, "外面下雨了，您带伞了吗？", "没有，我没有 umbrella。");
        let mut call = |name: &str, args: serde_json::Value| run_tool(&conn, &data, &conv, &mut run, name, &args, AT);

        assert_eq!(call("propose_word", json!({"text": " 伞 "})), "ok");
        assert!(call("propose_word", json!({"text": "伞"})).contains("already proposed"));
        assert!(call("propose_word", json!({"text": "茶"})).contains("already in the deck"));
        let unknown = call("propose_word", json!({"text": "umbrella"}));
        assert!(unknown.starts_with("rejected:") && unknown.contains("dictionary"), "{unknown}");
        assert!(call("propose_word", json!({})).starts_with("rejected:"));
        let tea = crate::cards::find_item(&conn, Language::Zh, Kind::Word, "茶").unwrap().unwrap();
        crate::cards::delete_item(&conn, &tea, AT).unwrap();
        assert_eq!(call("propose_word", json!({"text": "茶"})), "ok", "a deleted Word isn't in the deck");

        let p = proposals(&conn, &conv.id).unwrap().proposals;
        assert_eq!(p.len(), 2);
        let p = &p[1..];
        assert_eq!((p[0].kind, p[0].text.as_str(), p[0].english.as_str()), (Kind::Word, "伞", "umbrella"));
        assert_eq!(p[0].message_id, run.message_id);
        assert!(crate::cards::list_items(&conn, Language::Zh).unwrap().iter().all(|i| i.text != "伞"), "no Item until accepted");
    }

    #[test]
    fn corrections_and_sentences_need_every_field_and_are_deduplicated_on_their_text() {
        let conn = db::open_in_memory().unwrap();
        let data = zh();
        let (conv, mut run) = turn(&conn, &data, "您是第一次来吗？", "不，我昨天来了这里吃饭过。");
        let mut call = |name: &str, args: serde_json::Value| run_tool(&conn, &data, &conv, &mut run, name, &args, AT);

        let fix = json!({"original": "我昨天来了这里吃饭过", "corrected": "我昨天来这里吃过饭。", "english": "I came here to eat yesterday."});
        assert_eq!(call("propose_correction", fix.clone()), "ok");
        assert!(call("propose_correction", fix).contains("already proposed"));
        let same = json!({"original": "我来了。", "corrected": "我来了", "english": "I came."});
        assert!(call("propose_correction", same).contains("differ"), "a Correction must change something");
        assert!(call("propose_correction", json!({"original": "x", "corrected": "y"})).contains("pass english"));

        assert_eq!(call("propose_sentence", json!({"target": "非常感谢！", "english": "Thank you very much!"})), "ok");
        assert!(call("propose_sentence", json!({"target": "非常感谢", "english": "Many thanks"})).contains("already proposed"), "same normalised text");
        crate::cards::add_sentence(&conn, Language::Zh, "我要茶。", "I want tea.", None, crate::cards::Origin::Tutor).unwrap();
        assert!(call("propose_sentence", json!({"target": "我要茶", "english": "I want tea."})).contains("already in the deck"));

        let p = proposals(&conn, &conv.id).unwrap().proposals;
        let kinds: Vec<_> = p.iter().map(|p| (p.kind, p.text.as_str(), p.original.as_deref())).collect();
        assert_eq!(kinds, [(Kind::Sentence, "非常感谢！", None), (Kind::Correction, "我昨天来这里吃过饭。", Some("我昨天来了这里吃饭过"))], "newest first");
    }

    fn signals(conn: &Connection) -> Vec<(String, String, String)> {
        conn.prepare(
            "SELECT i.text, c.direction, r.outcome FROM review_log r JOIN card c ON c.id = r.card_id JOIN item i ON i.id = c.item_id
             WHERE r.source = 'evaluator' ORDER BY r.id",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap()
    }

    #[test]
    fn signals_go_to_the_words_card_in_that_direction_once_per_turn_and_never_schedule_it() {
        let conn = db::open_in_memory().unwrap();
        let data = zh();
        let (conv, mut run) = turn(&conn, &data, "您想喝什么？", "我要一杯茶。");
        let due = |conn: &Connection| -> i64 { conn.query_row("SELECT count(*) FROM card_state", [], |r| r.get(0)).unwrap() };
        let mut call = |name: &str, args: serde_json::Value| run_tool(&conn, &data, &conv, &mut run, name, &args, AT);

        assert_eq!(call("log_signal", json!({"text": "茶", "card_direction": "production", "verdict": "success"})), "ok");
        assert!(call("log_signal", json!({"text": "茶", "card_direction": "production", "verdict": "success"})).contains("already"));
        assert_eq!(call("log_signal", json!({"text": "茶", "card_direction": "recognition", "verdict": "fail"})), "ok");
        assert!(call("log_signal", json!({"text": "伞", "card_direction": "production", "verdict": "success"})).contains("not in the deck"));
        assert!(call("log_signal", json!({"text": "茶", "card_direction": "forward", "verdict": "success"})).contains("card_direction"));
        assert!(call("log_signal", json!({"text": "茶", "card_direction": "production", "verdict": "ok"})).contains("verdict"));

        assert_eq!(
            signals(&conn),
            [("茶".into(), "production".into(), "pass".into()), ("茶".into(), "recognition".into(), "fail".into())]
        );
        assert_eq!(due(&conn), 0, "no Card was scheduled");
    }

    #[test]
    fn search_deck_finds_words_by_lemma_and_sentences_by_text() {
        let conn = db::open_in_memory().unwrap();
        let data = zh();
        let (conv, mut run) = turn(&conn, &data, "您想喝什么？", "我要一杯茶。");
        crate::cards::add_sentence(&conn, Language::Zh, "我要茶。", "I want tea.", None, crate::cards::Origin::Tutor).unwrap();
        let found: serde_json::Value = serde_json::from_str(&run_tool(&conn, &data, &conv, &mut run, "search_deck", &json!({"text": "茶"}), AT)).unwrap();
        assert_eq!(found, json!([{"kind": "word", "text": "茶", "gloss": "tea"}, {"kind": "sentence", "text": "我要茶。", "gloss": "I want tea."}]));
        assert_eq!(run_tool(&conn, &data, &conv, &mut run, "search_deck", &json!({"text": "伞"}), AT), "no matches");
    }

    #[test]
    fn accepting_a_proposal_creates_its_item_from_the_evaluator_and_dismissing_creates_none() {
        let conn = db::open_in_memory().unwrap();
        let data = zh();
        let (conv, mut run) = turn(&conn, &data, "您带伞了吗？", "我没有 umbrella，我昨天来了这里吃饭过。");
        let mut call = |name: &str, args: serde_json::Value| run_tool(&conn, &data, &conv, &mut run, name, &args, AT);
        call("propose_word", json!({"text": "伞"}));
        call("propose_correction", json!({"original": "我昨天来了这里吃饭过", "corrected": "我昨天来这里吃过饭。", "english": "I ate here yesterday."}));
        call("propose_sentence", json!({"target": "非常感谢！", "english": "Thank you very much!"}));
        let [sentence, correction, word] = proposals(&conn, &conv.id).unwrap().proposals.try_into().unwrap();

        let word_item = accept(&conn, &data, &word.id).unwrap();
        let fix_item = accept(&conn, &data, &correction.id).unwrap();
        dismiss(&conn, &sentence.id).unwrap();
        assert!(accept(&conn, &data, &sentence.id).is_err(), "already acted on");
        assert!(dismiss(&conn, &word.id).is_err(), "already acted on");

        let w = crate::cards::get_item(&conn, &word_item).unwrap();
        assert_eq!((w.kind, w.origin, w.text.as_str(), w.gloss.as_str()), (Kind::Word, crate::cards::Origin::Evaluator, "伞", "umbrella"));
        let f = crate::cards::get_item(&conn, &fix_item).unwrap();
        assert_eq!((f.kind, f.origin, f.original.as_deref()), (Kind::Correction, crate::cards::Origin::Evaluator, Some("我昨天来了这里吃饭过")));
        assert_eq!(crate::cards::list_items(&conn, Language::Zh).unwrap().len(), 3, "茶, 伞 and the Correction: no Sentence");

        // Reopened later, each keeps its state.
        let after: Vec<_> = proposals(&conn, &conv.id).unwrap().proposals.into_iter().map(|p| (p.status, p.item_id)).collect();
        assert_eq!(after, [(ProposalStatus::Dismissed, None), (ProposalStatus::Accepted, Some(fix_item)), (ProposalStatus::Accepted, Some(word_item))]);
    }

    use genai::chat::{ChatRequest, ChatResponse, MessageContent, ToolCall, Usage};

    /// A fake model that answers each request with the next scripted reply: tool calls, a final
    /// text, or a failed call. It keeps the requests it got.
    struct Fake {
        script: std::collections::VecDeque<std::result::Result<MessageContent, &'static str>>,
        seen: Vec<ChatRequest>,
    }

    impl Fake {
        fn new(script: Vec<std::result::Result<MessageContent, &'static str>>) -> Fake {
            Fake { script: script.into(), seen: Vec::new() }
        }

        fn call(&mut self, req: ChatRequest) -> std::future::Ready<Result<ChatResponse>> {
            self.seen.push(req);
            let iden = genai::ModelIden::new(genai::adapter::AdapterKind::OpenAI, "fake");
            let next = self.script.pop_front().expect("the script ran out");
            std::future::ready(next.map_err(|e| Error::Invalid(e.into())).map(|content| ChatResponse {
                content,
                reasoning_content: None,
                model_iden: iden.clone(),
                provider_model_iden: iden,
                stop_reason: None,
                usage: Usage::default(),
                captured_raw_body: None,
                response_id: None,
            }))
        }
    }

    fn calls(calls: &[(&str, serde_json::Value)]) -> std::result::Result<MessageContent, &'static str> {
        let calls = calls
            .iter()
            .enumerate()
            .map(|(i, (name, args))| ToolCall { call_id: format!("c{i}"), fn_name: name.to_string(), fn_arguments: args.clone(), thought_signatures: None })
            .collect();
        Ok(MessageContent::from_tool_calls(calls))
    }

    /// One whole turn's evaluation against the fake, as the app runs it.
    fn evaluate_with(conn: &Connection, data: &LangData, conv: &Conversation, run: &mut Run, fake: &mut Fake) {
        let req = request(conv, &run.message_id).unwrap();
        let tool = |c: &ToolCall| run_tool(conn, data, conv, run, &c.fn_name, &c.fn_arguments, AT);
        let outcome = tauri::async_runtime::block_on(evaluate(|r| fake.call(r), "fake", req, tool));
        finish(conn, &run.message_id, Some(&model()), &outcome, AT).unwrap();
    }

    #[test]
    fn a_rejected_call_goes_back_to_the_model_which_fixes_it_in_the_same_run() {
        let conn = db::open_in_memory().unwrap();
        let data = zh();
        let (conv, mut run) = turn(&conn, &data, "外面下雨了，您带伞了吗？", "没有，我没有 umbrella。");
        let mut fake = Fake::new(vec![
            calls(&[("propose_word", json!({"text": "umbrella"})), ("search_deck", json!({"text": "茶"}))]),
            calls(&[("propose_word", json!({"text": "伞"}))]),
            Ok(MessageContent::from_text("done")),
        ]);
        evaluate_with(&conn, &data, &conv, &mut run, &mut fake);

        let first = fake.seen[0].clone();
        let system = first.system.unwrap();
        assert!(system.contains("evaluator in a Simplified Chinese learning app") && system.contains("HSK 3.0 band 2"), "{system}");
        let start = first.messages[0].content.first_text().unwrap().to_string();
        assert!(start.contains("Partner said: 外面下雨了") && start.contains("Learner wrote: 没有，我没有 umbrella。"), "{start}");
        let names: Vec<_> = first.tools.unwrap().iter().map(|t| t.name.as_str().to_string()).collect();
        assert_eq!(names, ["get_messages", "search_deck", "lookup_dictionary", "tokenise", "propose_word", "propose_correction", "propose_sentence", "log_signal"]);

        let answers = serde_json::to_string(&fake.seen[1].messages.last().unwrap().content).unwrap();
        assert!(answers.contains("rejected:") && answers.contains("isn't in the dictionary"), "the bounce reaches the model: {answers}");
        let p = proposals(&conn, &conv.id).unwrap();
        assert_eq!(p.proposals.iter().map(|p| p.text.as_str()).collect::<Vec<_>>(), ["伞"]);
        assert!(p.not_evaluated.is_empty());
        let model: (String, String, bool) = conn
            .query_row("SELECT provider, model, evaluated FROM evaluation WHERE message_id = ?1", [&run.message_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap();
        assert_eq!(model, ("google".into(), "gemini-flash".into(), true), "the run records its Provider and model");
    }

    #[test]
    fn the_coachs_feedback_is_in_the_starting_context() {
        let conn = db::open_in_memory().unwrap();
        let data = zh();
        let (conv, run) = turn(&conn, &data, "您觉得我们的菜怎么样？", "菜很好吃了了是我喜欢很。");
        let fb = conversation::Feedback { corrected: "菜很好吃，我很喜欢。".into(), explanation_en: "很 goes before 喜欢.".into() };
        conversation::add_feedback(&conn, &conv.id, &fb, &model(), AT).unwrap();
        conversation::add_partner(&conn, &conv.id, "请再说一次。", &model(), AT).unwrap();
        let conv = conversation::get(&conn, &conv.id).unwrap();
        let start = request(&conv, &run.message_id).unwrap().messages[0].content.first_text().unwrap().to_string();
        assert!(start.contains("Coach feedback this turn") && start.contains("菜很好吃，我很喜欢。"), "{start}");
        assert!(start.contains("indices 0-3"), "{start}");
    }

    #[test]
    fn a_turn_whose_run_fails_twice_is_not_evaluated_and_keeps_what_was_already_validated() {
        let conn = db::open_in_memory().unwrap();
        let data = zh();
        let (conv, mut run) = turn(&conn, &data, "您带伞了吗？", "没有，我没有 umbrella。");
        let mut fake = Fake::new(vec![
            calls(&[("propose_word", json!({"text": "伞"})), ("log_signal", json!({"text": "没有", "card_direction": "production", "verdict": "success"}))]),
            Err("the Provider timed out"),
            // The retry starts over: the same calls again, then another failure.
            calls(&[("propose_word", json!({"text": "伞"}))]),
            Err("the Provider timed out"),
        ]);
        evaluate_with(&conn, &data, &conv, &mut run, &mut fake);

        assert_eq!(fake.seen.len(), 4, "tried twice");
        let p = proposals(&conn, &conv.id).unwrap();
        assert_eq!(p.not_evaluated, [run.message_id.clone()]);
        assert_eq!(p.proposals.len(), 1, "the validated Proposal stays, once");
        let error: String = conn.query_row("SELECT error FROM evaluation WHERE message_id = ?1", [&run.message_id], |r| r.get(0)).unwrap();
        assert!(error.contains("timed out"), "{error}");
        assert_eq!(to_evaluate(&conn, &conv).unwrap(), None, "a finished turn isn't run again");
    }

    #[test]
    fn only_the_latest_learner_message_is_judged_and_only_once() {
        let conn = db::open_in_memory().unwrap();
        let data = zh();
        let (conv, run) = turn(&conn, &data, "您想喝什么？", "我要一杯茶。");
        assert_eq!(to_evaluate(&conn, &conv).unwrap(), Some(run.message_id.clone()));
        conversation::add_partner(&conn, &conv.id, "好的。", &model(), AT).unwrap();
        let conv = conversation::get(&conn, &conv.id).unwrap();
        assert_eq!(to_evaluate(&conn, &conv).unwrap(), Some(run.message_id.clone()), "judged once the Partner has replied");
        finish(&conn, &run.message_id, Some(&model()), &Ok(()), AT).unwrap();
        assert_eq!(to_evaluate(&conn, &conv).unwrap(), None);
    }
}

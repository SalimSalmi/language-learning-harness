//! Conversations: the Scenario, the transcript, and the Partner and Coach prompts (spec §8).
//! The calls themselves go through `llm`; this module builds their requests and stores their results.

use crate::error::{Error, Result};
use crate::llm::ModelRef;
use crate::settings::Language;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use genai::chat::{ChatMessage, ChatOptions, ChatRequest, ChatResponseFormat, JsonSpec, Tool};
use specta::Type;

/// Built from a topic by the setup call; the Learner can edit it before the Partner speaks first.
#[derive(Serialize, Deserialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Scenario {
    pub setting: String,
    pub partner_role: String,
    pub learner_role: String,
    /// Empty when there's none.
    pub goal: String,
}

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Partner,
    Learner,
    /// The Coach's Feedback: `text` is its corrected version.
    Feedback,
}

impl Role {
    fn code(self) -> &'static str {
        match self {
            Role::Partner => "partner",
            Role::Learner => "learner",
            Role::Feedback => "feedback",
        }
    }

    fn from_code(code: &str) -> Option<Role> {
        [Role::Partner, Role::Learner, Role::Feedback].into_iter().find(|r| r.code() == code)
    }
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub role: Role,
    pub text: String,
    /// Feedback only: the Coach's plain-English explanation.
    pub explanation: Option<String>,
    /// Who wrote a Partner or Feedback message; `None` for the Learner's.
    pub model: Option<ModelRef>,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub language: Language,
    pub topic: String,
    pub scenario: Scenario,
    /// The Level it started at.
    pub level: String,
    /// The due Words given to the Partner, fixed when it started.
    pub due_words: Vec<String>,
    pub started_at: String,
    pub messages: Vec<Message>,
    /// The Partner speaks next: there are no messages yet, or the last is the Learner's or Feedback whose
    /// nudge never came (the call failed, or the app closed).
    pub awaiting_partner: bool,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    pub id: String,
    pub topic: String,
    pub level: String,
    pub started_at: String,
}

/// The Coach's answer, stored as a Feedback message.
#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Feedback {
    pub corrected: String,
    pub explanation_en: String,
}

/// The Learner's next message. The Partner speaks first, and a message still waiting for its reply
/// (the call failed, or the app closed) has to get one before the Learner can send another.
pub fn add_learner(conn: &Connection, id: &str, text: &str, at: &str) -> Result<()> {
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::Invalid("write a message first".into()));
    }
    if get(conn, id)?.awaiting_partner {
        return Err(Error::Invalid("the Partner hasn't replied yet: retry its reply first".into()));
    }
    insert(conn, id, Role::Learner, text, None, None, at)
}

pub fn add_partner(conn: &Connection, id: &str, text: &str, model: &ModelRef, at: &str) -> Result<()> {
    insert(conn, id, Role::Partner, text.trim(), None, Some(model), at)
}

pub fn add_feedback(conn: &Connection, id: &str, feedback: &Feedback, model: &ModelRef, at: &str) -> Result<()> {
    insert(conn, id, Role::Feedback, feedback.corrected.trim(), Some(feedback.explanation_en.trim()), Some(model), at)
}

fn insert(conn: &Connection, id: &str, role: Role, text: &str, explanation: Option<&str>, model: Option<&ModelRef>, at: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO message (id, conversation_id, role, text, explanation, provider, model, sent_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![crate::cards::new_id(), id, role.code(), text, explanation, model.map(|m| m.provider.code()), model.map(|m| &m.model), at],
    )?;
    Ok(())
}

/// Starts a Conversation at the language's current Level.
pub fn start(conn: &Connection, language: Language, topic: &str, scenario: &Scenario, at: &str) -> Result<String> {
    let level = crate::settings::level(conn, language)?;
    let due = serde_json::to_string(&due_words(conn, language, at)?).expect("strings serialise");
    let id = crate::cards::new_id();
    conn.execute(
        "INSERT INTO conversation (id, language, topic, setting, partner_role, learner_role, goal, level, due_words, started_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
        params![
            id,
            language.code(),
            topic.trim(),
            scenario.setting.trim(),
            scenario.partner_role.trim(),
            scenario.learner_role.trim(),
            scenario.goal.trim(),
            level,
            due,
            at
        ],
    )?;
    Ok(id)
}

/// The language's name as prompts give it.
fn prompt_name(language: Language) -> &'static str {
    match language {
        Language::Zh => "Simplified Chinese",
        Language::Nl => "Dutch",
    }
}

impl Scenario {
    /// One line for the prompts, e.g. "A bank. Partner: the clerk. Learner: a customer. Goal: open an account."
    pub fn text(&self) -> String {
        let mut s = format!("{} Partner: {}. Learner: {}.", self.setting, self.partner_role, self.learner_role);
        if !self.goal.is_empty() {
            s += &format!(" Goal: {}.", self.goal);
        }
        s
    }
}

// Ported from the prototype's run.py (prototype/evaluator-behaviour), verified on a flash-class model.
const PARTNER: &str = "You are a conversation partner in a {name} practice role-play.
Scenario: {scenario}
The Learner's level: {level}. Match your vocabulary and sentence length to it.

Rules:
- Write ONLY in {name}, stay in character, keep replies to 1-3 short sentences.
- Reply to the {name} part of the Learner's message. English asides are notes for someone else; ignore them.
- One small mistake in an otherwise fine message: never correct it, just carry on naturally.
- Call `call_coach` when the Learner's message is clearly wrong (badly scrambled or with several errors, even if
  you can guess the meaning) or the Learner explicitly asks for help (e.g. \"how do I say...\"). After the coach answers, the app shows its
  feedback to the Learner; you then write only a short in-character nudge inviting them to try again.
- Where natural (never forced), use these words the Learner is reviewing: {due}";

const COACH: &str = "You are a {name} language coach for an English-speaking learner at level {level}.
You get the last thing the role-play partner said and the Learner's message, which was either clearly wrong or a
request for help. Use the tools if useful. Then answer with ONLY a JSON object:
{\"corrected\": \"<what the Learner should have said, in {name}, as close to their intent as possible>\",
  \"explanation_en\": \"<1-3 sentences of plain-English explanation suited to the level>\"}";

/// Not in the prototype: it opened mid-transcript. Some Providers need a user turn before the first reply.
const OPENING: &str = "(The Learner has just arrived. Open the role-play in character.)";

/// A tool whose parameters are all required strings, as `(name, description)`.
pub fn tool(name: &str, description: &str, params: &[(&str, &str)]) -> Tool {
    let props: serde_json::Map<_, _> =
        params.iter().map(|(k, d)| (k.to_string(), serde_json::json!({"type": "string", "description": d}))).collect();
    let required: Vec<_> = params.iter().map(|(k, _)| *k).collect();
    Tool::new(name)
        .with_description(description)
        .with_schema(serde_json::json!({"type": "object", "properties": props, "required": required}))
}

pub const CALL_COACH: &str = "call_coach";

/// The Partner's next call: the Scenario, the Level and the due Words in the system prompt, then the
/// whole transcript. Feedback stays out: the Partner never sees it except in the turn it's given.
pub fn partner_request(c: &Conversation) -> ChatRequest {
    let name = prompt_name(c.language);
    let due = if c.due_words.is_empty() { "(none)".to_string() } else { c.due_words.join(", ") };
    let system = PARTNER
        .replace("{name}", name)
        .replace("{scenario}", &c.scenario.text())
        .replace("{level}", &c.level)
        .replace("{due}", &due);
    let mut messages = vec![ChatMessage::user(OPENING)];
    for m in &c.messages {
        match m.role {
            Role::Partner => messages.push(ChatMessage::assistant(m.text.as_str())),
            Role::Learner => messages.push(ChatMessage::user(m.text.as_str())),
            Role::Feedback => {}
        }
    }
    let req = ChatRequest::new(messages).with_system(system);
    // Feedback whose nudge never came: ask for the nudge again rather than for a second Coach call.
    if let Some(m) = c.messages.last().filter(|m| m.role == Role::Feedback) {
        let answer = serde_json::json!({"corrected": m.text, "explanation_en": m.explanation});
        return req.append_message(ChatMessage::user(format!(
            "(The coach has already given the Learner this feedback: {answer}. Write only a short in-character nudge inviting them to try again.)"
        )));
    }
    req.with_tools([tool(CALL_COACH, "Ask the coach for feedback on the Learner's last message.", &[("reason", "why")])])
}

/// The Partner's request after it called the Coach: its tool calls, each answered (Providers require it),
/// the first `call_coach` with the Feedback.
pub fn with_coach_answer(req: ChatRequest, end: &genai::chat::StreamEnd, feedback: &Feedback) -> ChatRequest {
    use genai::chat::{ToolCall, ToolResponse};
    let calls: Vec<ToolCall> = end.captured_tool_calls().unwrap_or_default().into_iter().cloned().collect();
    let answer = serde_json::json!({"corrected": feedback.corrected, "explanation_en": feedback.explanation_en}).to_string();
    let mut answered = false;
    let responses: Vec<_> = calls
        .iter()
        .map(|c| {
            let first = c.fn_name == CALL_COACH && !std::mem::replace(&mut answered, true);
            ToolResponse::from_tool_call(c, if first { answer.clone() } else { "already answered".into() })
        })
        .collect();
    let assistant = match &end.captured_content {
        Some(content) => ChatMessage::assistant(content.clone()),
        None => ChatMessage::from(calls),
    };
    req.append_message(assistant).append_message(ChatMessage::from(responses))
}

/// Whether the Partner's reply called the Coach.
pub fn called_coach(end: &genai::chat::StreamEnd) -> bool {
    end.captured_tool_calls().unwrap_or_default().iter().any(|c| c.fn_name == CALL_COACH)
}

/// The Coach's call, for the Learner's last message and the Partner message before it.
pub fn coach_request(c: &Conversation) -> ChatRequest {
    let last = |role| c.messages.iter().rev().find(|m| m.role == role).map_or("", |m| m.text.as_str());
    let system = COACH.replace("{name}", prompt_name(c.language)).replace("{level}", &c.level);
    ChatRequest::from_user(format!("Partner said: {}\nLearner wrote: {}", last(Role::Partner), last(Role::Learner)))
        .with_system(system)
        .with_tools([
            tool("lookup_dictionary", "Look up a word or phrase in the dictionary.", &[("text", "word or phrase")]),
            tool("tokenise", "Split target-language text into words with lemmas.", &[("text", "text")]),
            tool("get_messages", "Get transcript messages by index range (0 = first).", &[("start", "first index"), ("end", "last index, inclusive")]),
        ])
}

/// The JSON object in a model's answer, which may wrap it in prose or a code fence.
fn json_in<T: serde::de::DeserializeOwned>(raw: &str, who: &str) -> Result<T> {
    let bad = || Error::Invalid(format!("{who} didn't answer with the JSON it was asked for: {raw}"));
    let (Some(a), Some(b)) = (raw.find('{'), raw.rfind('}')) else { return Err(bad()) };
    serde_json::from_str(raw.get(a..=b).ok_or_else(bad)?).map_err(|_| bad())
}

/// The Coach's answer.
pub fn parse_feedback(raw: &str) -> Result<Feedback> {
    let f: Feedback = json_in(raw, "the Coach")?;
    if f.corrected.trim().is_empty() || f.explanation_en.trim().is_empty() {
        return Err(Error::Invalid(format!("the Coach left out its corrected text or explanation: {raw}")));
    }
    Ok(f)
}

/// Runs one of the Coach's read-only tools. Bad calls come back as a "rejected: …" result the Coach can read.
pub fn coach_tool(data: &crate::langdata::LangData, c: &Conversation, name: &str, args: &serde_json::Value) -> String {
    let arg = |k: &str| args.get(k).and_then(|v| v.as_str()).map(str::trim);
    let out = match (name, arg("text")) {
        ("lookup_dictionary", Some(text)) => lookup(data, text),
        ("tokenise", Some(text)) => tokens(data, text),
        ("get_messages", _) => {
            let index = |k| arg(k).and_then(|v| v.parse::<usize>().ok()).ok_or_else(|| format!("rejected: {k} must be a message index"));
            index("start").and_then(|a| Ok((a, index("end")?))).map(|(a, b)| {
                let msgs: Vec<_> = c.messages.iter().enumerate().skip(a).take((b + 1).saturating_sub(a))
                    .map(|(i, m)| serde_json::json!({"index": i, "role": m.role, "text": m.text}))
                    .collect();
                serde_json::Value::from(msgs)
            })
        }
        ("lookup_dictionary" | "tokenise", None) => Err("rejected: pass the text".into()),
        _ => Err(format!("rejected: unknown tool {name}")),
    };
    match out {
        Ok(v) => v.to_string(),
        Err(e) => e,
    }
}

/// Dictionary entries for `text`, or else for the lemmas of its words.
fn lookup(data: &crate::langdata::LangData, text: &str) -> std::result::Result<serde_json::Value, String> {
    let mut entries = data.lookup(text).map_err(|e| e.to_string())?;
    if entries.is_empty() {
        for span in data.tokenise(text).map_err(|e| e.to_string())? {
            if let Some(lemma) = span.lemmas.first() {
                entries.extend(data.lookup(lemma).map_err(|e| e.to_string())?.into_iter().take(2));
            }
        }
    }
    if entries.is_empty() {
        return Ok("not found".into());
    }
    let brief: Vec<_> = entries.iter().take(6)
        .map(|e| serde_json::json!({"headword": e.headword, "reading": e.reading, "gender": e.gender, "glosses": e.glosses.iter().take(4).collect::<Vec<_>>()}))
        .collect();
    Ok(brief.into())
}

fn tokens(data: &crate::langdata::LangData, text: &str) -> std::result::Result<serde_json::Value, String> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let spans = data.tokenise(text).map_err(|e| e.to_string())?;
    let out: Vec<_> = spans.iter()
        .map(|s| serde_json::json!({"text": String::from_utf16_lossy(&units[s.start as usize..s.end as usize]), "lemmas": s.lemmas}))
        .collect();
    Ok(out.into())
}

/// The Scenarios of the language's last 10 Conversations, so suggestions don't repeat them.
pub fn recent_scenarios(conn: &Connection, language: Language) -> Result<Vec<String>> {
    let mut stmt = conn.prepare(
        "SELECT setting, partner_role, learner_role, goal FROM conversation WHERE language = ?1 ORDER BY id DESC LIMIT 10",
    )?;
    let rows = stmt.query_map([language.code()], |r| {
        Ok(Scenario { setting: r.get(0)?, partner_role: r.get(1)?, learner_role: r.get(2)?, goal: r.get(3)? }.text())
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// Topic suggestions and Scenario setup: one call each with the Default model, answered in JSON.
pub fn suggest_request(language: Language, level: &str, recent: &[String]) -> (ChatRequest, ChatOptions) {
    let recent = if recent.is_empty() { "(none yet)".to_string() } else { recent.join("\n") };
    let prompt = format!(
        "Suggest 3 topics for a {name} role-play with an English-speaking learner at level {level}. Each is a short \
         English phrase (2-6 words) naming an everyday situation that suits the level. Make the 3 different from each \
         other and from these recent scenarios:\n{recent}\n\nAnswer with ONLY a JSON object: {{\"topics\": [\"...\", \"...\", \"...\"]}}",
        name = prompt_name(language),
    );
    let schema = serde_json::json!({
        "type": "object", "additionalProperties": false, "required": ["topics"],
        "properties": {"topics": {"type": "array", "items": {"type": "string"}, "minItems": 3, "maxItems": 3}},
    });
    (ChatRequest::from_user(prompt), json_options("topics", schema, 0.9))
}

pub fn parse_topics(raw: &str) -> Result<Vec<String>> {
    #[derive(Deserialize)]
    struct Topics {
        topics: Vec<String>,
    }
    let t: Topics = json_in(raw, "the model")?;
    Ok(t.topics.into_iter().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).take(3).collect())
}

pub fn scenario_request(language: Language, level: &str, topic: &str, context: &str) -> (ChatRequest, ChatOptions) {
    let context = if context.trim().is_empty() { String::new() } else { format!("\nThe Learner adds: {}", context.trim()) };
    let prompt = format!(
        "Turn this topic into a role-play Scenario for a {name} practice conversation with an English-speaking learner \
         at level {level}.\nTopic: {topic}{context}\n\nWrite each field in English:\n\
         - setting: one sentence on where and when;\n\
         - partner_role: who the conversation partner plays, e.g. \"the waiter\";\n\
         - learner_role: who the Learner plays;\n\
         - goal: what the Learner should try to get done, or \"\" for none.\n\
         Answer with ONLY a JSON object with those four string fields.",
        name = prompt_name(language),
        topic = topic.trim(),
    );
    let str = serde_json::json!({"type": "string"});
    let schema = serde_json::json!({
        "type": "object", "additionalProperties": false, "required": ["setting", "partner_role", "learner_role", "goal"],
        "properties": {"setting": str, "partner_role": str, "learner_role": str, "goal": str},
    });
    (ChatRequest::from_user(prompt), json_options("scenario", schema, 0.8))
}

pub fn parse_scenario(raw: &str) -> Result<Scenario> {
    #[derive(Deserialize)]
    struct Raw {
        setting: String,
        partner_role: String,
        learner_role: String,
        #[serde(default)]
        goal: String,
    }
    let r: Raw = json_in(raw, "the model")?;
    Ok(Scenario { setting: r.setting, partner_role: r.partner_role, learner_role: r.learner_role, goal: r.goal })
}

/// Thinking models count their hidden reasoning toward this cap, so it is far above what any reply needs.
const MAX_TOKENS: u32 = 4096; // older models cap their output at 4096

fn json_options(name: &str, schema: serde_json::Value, temperature: f64) -> ChatOptions {
    ChatOptions::default()
        .with_temperature(temperature)
        .with_max_tokens(MAX_TOKENS)
        .with_response_format(ChatResponseFormat::JsonSpec(JsonSpec::new(name, schema)))
}

/// Temperatures are hardcoded per agent and not exposed (spec §7), low for the Coach.
pub fn partner_options() -> ChatOptions {
    ChatOptions::default().with_temperature(0.7).with_max_tokens(MAX_TOKENS).with_capture_tool_calls(true).with_capture_content(true)
}

pub fn coach_options() -> ChatOptions {
    ChatOptions::default().with_temperature(0.2).with_max_tokens(MAX_TOKENS)
}

/// How many due Words the Partner gets.
const DUE_WORDS: u32 = 25;

/// Words with a Card due at `at`, most overdue first. Suspended and deleted Items don't count.
fn due_words(conn: &Connection, language: Language, at: &str) -> Result<Vec<String>> {
    let today = crate::cards::day_of(conn, at)?;
    let mut stmt = conn.prepare(
        "SELECT i.text FROM item i JOIN card c ON c.item_id = i.id JOIN card_state s ON s.card_id = c.id
         WHERE i.language = ?1 AND i.kind = 'word' AND NOT i.suspended AND i.deleted_at IS NULL AND s.due_day <= ?2
         GROUP BY i.id ORDER BY min(s.due_day), i.id LIMIT ?3",
    )?;
    let rows = stmt.query_map(params![language.code(), today, DUE_WORDS], |r| r.get(0))?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

pub fn get(conn: &Connection, id: &str) -> Result<Conversation> {
    let c = conn
        .query_row(
            "SELECT language, topic, setting, partner_role, learner_role, goal, level, due_words, started_at
             FROM conversation WHERE id = ?1",
            [id],
            |r| {
                Ok(Conversation {
                    id: id.to_string(),
                    language: Language::from_code(&r.get::<_, String>(0)?),
                    topic: r.get(1)?,
                    scenario: Scenario { setting: r.get(2)?, partner_role: r.get(3)?, learner_role: r.get(4)?, goal: r.get(5)? },
                    level: r.get(6)?,
                    due_words: serde_json::from_str(&r.get::<_, String>(7)?).unwrap_or_default(),
                    started_at: r.get(8)?,
                    messages: Vec::new(),
                    awaiting_partner: false,
                })
            },
        )
        .optional()?;
    let Some(mut c) = c else { return Err(Error::Invalid(format!("no Conversation {id}"))) };
    c.messages = messages(conn, id)?;
    c.awaiting_partner = c.messages.last().is_none_or(|m| m.role != Role::Partner);
    Ok(c)
}

fn messages(conn: &Connection, id: &str) -> Result<Vec<Message>> {
    let mut stmt =
        conn.prepare("SELECT id, role, text, explanation, provider, model FROM message WHERE conversation_id = ?1 ORDER BY id")?;
    let rows = stmt.query_map([id], |r| {
        let role: String = r.get(1)?;
        let role = Role::from_code(&role)
            .ok_or_else(|| rusqlite::Error::FromSqlConversionFailure(1, rusqlite::types::Type::Text, format!("role {role}").into()))?;
        let provider: Option<String> = r.get(4)?;
        let model: Option<String> = r.get(5)?;
        Ok(Message {
            id: r.get(0)?,
            role,
            text: r.get(2)?,
            explanation: r.get(3)?,
            model: provider
                .and_then(|p| crate::llm::Provider::from_code(&p))
                .zip(model)
                .map(|(provider, model)| ModelRef { provider, model }),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The language's Conversations, newest first.
pub fn list(conn: &Connection, language: Language) -> Result<Vec<Summary>> {
    let mut stmt =
        conn.prepare("SELECT id, topic, level, started_at FROM conversation WHERE language = ?1 ORDER BY id DESC")?;
    let rows = stmt.query_map([language.code()], |r| {
        Ok(Summary { id: r.get(0)?, topic: r.get(1)?, level: r.get(2)?, started_at: r.get(3)? })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use genai::chat::ChatRole;

    const AT: &str = "2026-12-30T10:00:00+01:00";

    fn bank() -> Scenario {
        Scenario {
            setting: "A bank in Shanghai.".into(),
            partner_role: "the clerk".into(),
            learner_role: "a customer".into(),
            goal: "open an account".into(),
        }
    }

    #[test]
    fn a_conversation_records_its_scenario_and_the_level_it_started_at() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_level(&conn, Language::Zh, "HSK 3.0 band 2").unwrap();
        let id = start(&conn, Language::Zh, "At the bank", &bank(), AT).unwrap();
        // Changing the Level later affects new Conversations only.
        crate::settings::set_level(&conn, Language::Zh, "HSK 3.0 band 4").unwrap();

        let c = get(&conn, &id).unwrap();
        assert_eq!((c.topic.as_str(), c.level.as_str()), ("At the bank", "HSK 3.0 band 2"));
        assert_eq!(c.scenario, bank());
        assert!(c.messages.is_empty());
        let listed = list(&conn, Language::Zh).unwrap();
        assert_eq!(listed.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), [id.as_str()]);
        assert!(list(&conn, Language::Nl).unwrap().is_empty(), "per language");
    }

    #[test]
    fn the_partner_gets_up_to_25_due_words_fixed_when_the_conversation_starts() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_level(&conn, Language::Zh, "HSK 3.0 band 1").unwrap();
        let words: Vec<(String, String)> = (0..30).map(|i| (format!("词{i:02}"), format!("word {i}"))).collect();
        let entries: Vec<(&str, &str)> = words.iter().map(|(w, g)| (w.as_str(), g.as_str())).collect();
        let data = crate::langdata::fixture(Language::Zh, &entries, &[], &[]);
        crate::cards::ensure_starter(&conn, &data, Language::Zh).unwrap();
        crate::settings::set_daily_targets(&conn, Language::Zh, 100, 30, AT).unwrap();
        // Rate each Word's first Card once on Monday: Good, so all come due again later. 词00 is rated Easy,
        // so it's due last; 词01 is suspended.
        let mon = "2026-12-28T10:00:00+01:00";
        let mut seen = std::collections::HashSet::new();
        while let Some(c) = crate::cards::next_card(&conn, Language::Zh, mon).unwrap().card {
            if !seen.insert(c.item.id.clone()) { break; }
            crate::cards::rate(&conn, &c.card_id, if c.item.text == "词00" { 4 } else { 3 }, mon).unwrap();
            if c.item.text == "词01" { crate::cards::set_suspended(&conn, &c.item.id, true).unwrap(); }
        }
        let later = "2027-01-20T10:00:00+01:00";
        let none_due_yet = start(&conn, Language::Zh, "Early", &bank(), mon).unwrap();
        assert_eq!(get(&conn, &none_due_yet).unwrap().due_words, Vec::<String>::new(), "nothing is due on Monday");

        let id = start(&conn, Language::Zh, "At the bank", &bank(), later).unwrap();
        let due = get(&conn, &id).unwrap().due_words;
        assert_eq!(due.len(), 25);
        assert!(!due.contains(&"词01".to_string()), "suspended");
        assert!(!due.contains(&"词00".to_string()), "due later than the rest, so past the 25");
        assert_eq!(due[0], "词02");
    }

    fn roles(c: &Conversation) -> Vec<(Role, &str)> {
        c.messages.iter().map(|m| (m.role, m.text.as_str())).collect()
    }

    #[test]
    fn a_conversation_resumes_where_it_left_off_and_every_reply_records_its_model() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_level(&conn, Language::Zh, "HSK 3.0 band 2").unwrap();
        let id = start(&conn, Language::Zh, "At the bank", &bank(), AT).unwrap();
        let partner = ModelRef { provider: crate::llm::Provider::Google, model: "gemini-flash".into() };
        let coach = ModelRef { provider: crate::llm::Provider::Anthropic, model: "claude-haiku".into() };

        assert!(get(&conn, &id).unwrap().awaiting_partner, "the Partner speaks first");
        assert!(add_learner(&conn, &id, "你好", AT).is_err());
        add_partner(&conn, &id, "你好！欢迎光临。", &partner, AT).unwrap();
        assert!(!get(&conn, &id).unwrap().awaiting_partner);
        assert!(add_learner(&conn, &id, "  ", AT).is_err(), "empty");
        add_learner(&conn, &id, "我要开户 account。", AT).unwrap();
        // The reply failed: the message waits for it, and the Learner can't send another meanwhile.
        assert!(get(&conn, &id).unwrap().awaiting_partner);
        assert!(add_learner(&conn, &id, "我要开户。", AT).is_err());

        let fb = Feedback { corrected: "我要开一个账户。".into(), explanation_en: "账户 is account.".into() };
        add_feedback(&conn, &id, &fb, &coach, AT).unwrap();
        assert!(get(&conn, &id).unwrap().awaiting_partner, "the nudge is still to come");
        add_partner(&conn, &id, "好的，请再说一次。", &partner, AT).unwrap();

        let c = get(&conn, &id).unwrap();
        assert_eq!(
            roles(&c),
            [
                (Role::Partner, "你好！欢迎光临。"),
                (Role::Learner, "我要开户 account。"),
                (Role::Feedback, "我要开一个账户。"),
                (Role::Partner, "好的，请再说一次。"),
            ]
        );
        assert_eq!(c.messages[2].explanation.as_deref(), Some("账户 is account."));
        let models: Vec<_> = c.messages.iter().map(|m| m.model.clone()).collect();
        assert_eq!(models, [Some(partner.clone()), None, Some(coach), Some(partner)]);
        assert!(!c.awaiting_partner);
    }

    fn texts(req: &ChatRequest) -> Vec<(ChatRole, String)> {
        req.messages.iter().map(|m| (m.role.clone(), m.content.first_text().unwrap_or_default().to_string())).collect()
    }

    #[test]
    fn the_partner_gets_the_scenario_level_due_words_and_transcript_but_not_feedback() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_level(&conn, Language::Nl, "CEFR A2").unwrap();
        let bakery = Scenario {
            setting: "A bakery in Utrecht.".into(),
            partner_role: "the baker".into(),
            learner_role: "a customer".into(),
            goal: String::new(),
        };
        assert_eq!(bakery.text(), "A bakery in Utrecht. Partner: the baker. Learner: a customer.");
        assert_eq!(bank().text(), "A bank in Shanghai. Partner: the clerk. Learner: a customer. Goal: open an account.");

        let id = start(&conn, Language::Nl, "Buying bread", &bakery, AT).unwrap();
        let opening = partner_request(&get(&conn, &id).unwrap());
        let system = opening.system.clone().unwrap();
        for part in ["Dutch practice role-play", "Scenario: A bakery in Utrecht.", "level: CEFR A2", "Write ONLY in Dutch", "call_coach"] {
            assert!(system.contains(part), "{part:?} in {system}");
        }
        assert_eq!(texts(&opening).len(), 1, "a first user turn so the Partner can open: some Providers need one");
        assert_eq!(opening.tools.as_ref().unwrap()[0].name.as_str(), "call_coach");

        let m = ModelRef { provider: crate::llm::Provider::Ollama, model: "gemma3".into() };
        add_partner(&conn, &id, "Goedemorgen!", &m, AT).unwrap();
        add_learner(&conn, &id, "Ik heb geld niet kaart.", AT).unwrap();
        add_feedback(&conn, &id, &Feedback { corrected: "Ik heb geen kaart.".into(), explanation_en: "Use geen.".into() }, &m, AT).unwrap();
        add_partner(&conn, &id, "Probeer het nog eens!", &m, AT).unwrap();
        add_learner(&conn, &id, "Ik heb geen kaart.", AT).unwrap();
        let req = partner_request(&get(&conn, &id).unwrap());
        assert_eq!(
            texts(&req)[1..],
            [
                (ChatRole::Assistant, "Goedemorgen!".into()),
                (ChatRole::User, "Ik heb geld niet kaart.".into()),
                (ChatRole::Assistant, "Probeer het nog eens!".into()),
                (ChatRole::User, "Ik heb geen kaart.".into()),
            ]
        );
        assert!(req.system.unwrap().contains("use these words the Learner is reviewing: (none)"));
    }

    #[test]
    fn the_coach_reads_the_last_exchange_and_answers_with_corrected_and_an_explanation() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_level(&conn, Language::Zh, "HSK 3.0 band 2").unwrap();
        let id = start(&conn, Language::Zh, "At the bank", &bank(), AT).unwrap();
        let m = ModelRef { provider: crate::llm::Provider::Ollama, model: "gemma3".into() };
        add_partner(&conn, &id, "您觉得我们的菜怎么样？", &m, AT).unwrap();
        add_learner(&conn, &id, "菜很好吃了了是我喜欢很。", AT).unwrap();
        let req = coach_request(&get(&conn, &id).unwrap());
        let system = req.system.clone().unwrap();
        assert!(system.contains("Simplified Chinese language coach") && system.contains("level HSK 3.0 band 2"), "{system}");
        assert_eq!(texts(&req), [(ChatRole::User, "Partner said: 您觉得我们的菜怎么样？\nLearner wrote: 菜很好吃了了是我喜欢很。".into())]);
        let names: Vec<_> = req.tools.unwrap().iter().map(|t| t.name.as_str().to_string()).collect();
        assert_eq!(names, ["lookup_dictionary", "tokenise", "get_messages"], "read-only: it never proposes anything");

        let want = Feedback { corrected: "菜很好吃，我很喜欢。".into(), explanation_en: "Drop 了了; 很 goes before 喜欢.".into() };
        let json = r#"{"corrected": "菜很好吃，我很喜欢。", "explanation_en": "Drop 了了; 很 goes before 喜欢."}"#;
        assert_eq!(parse_feedback(json).unwrap(), want);
        assert_eq!(parse_feedback(&format!("Here you go:\n```json\n{json}\n```")).unwrap(), want);
        assert!(parse_feedback("I think they meant 我很喜欢.").is_err());
        assert!(parse_feedback(r#"{"corrected": ""}"#).is_err());
    }

    #[test]
    fn the_coachs_tools_look_up_tokenise_and_read_the_transcript() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_level(&conn, Language::Nl, "CEFR A2").unwrap();
        let data = crate::langdata::fixture(Language::Nl, &[("ruiken", "to smell"), ("brood", "bread")], &[("ruikt", "ruiken")], &[]);
        let id = start(&conn, Language::Nl, "Bread", &bank(), AT).unwrap();
        let m = ModelRef { provider: crate::llm::Provider::Ollama, model: "gemma3".into() };
        add_partner(&conn, &id, "Goedemorgen!", &m, AT).unwrap();
        add_learner(&conn, &id, "Het brood ruikt.", AT).unwrap();
        let c = get(&conn, &id).unwrap();
        let call = |name: &str, args: serde_json::Value| -> serde_json::Value {
            let out = coach_tool(&data, &c, name, &args);
            serde_json::from_str(&out).unwrap_or(serde_json::Value::String(out))
        };

        let found = call("lookup_dictionary", serde_json::json!({"text": "ruikt"}));
        assert_eq!(found[0]["headword"], "ruiken", "lemmatised: {found}");
        assert_eq!(found[0]["glosses"][0], "to smell");
        assert_eq!(call("lookup_dictionary", serde_json::json!({"text": "fiets"})), "not found");

        let tokens = call("tokenise", serde_json::json!({"text": "Het brood ruikt."}));
        assert_eq!(tokens[2], serde_json::json!({"text": "ruikt", "lemmas": ["ruiken"]}), "{tokens}");

        let msgs = call("get_messages", serde_json::json!({"start": "1", "end": "5"}));
        assert_eq!(msgs, serde_json::json!([{"index": 1, "role": "learner", "text": "Het brood ruikt."}]));
        assert!(call("get_messages", serde_json::json!({"start": "x"})).as_str().unwrap().starts_with("rejected:"));
        assert!(call("propose_word", serde_json::json!({"text": "brood"})).as_str().unwrap().starts_with("rejected:"));
    }

    #[test]
    fn a_nudge_that_failed_is_retried_from_the_saved_feedback_without_calling_the_coach_again() {
        let conn = db::open_in_memory().unwrap();
        crate::settings::set_level(&conn, Language::Nl, "CEFR A2").unwrap();
        let id = start(&conn, Language::Nl, "Bread", &bank(), AT).unwrap();
        let m = ModelRef { provider: crate::llm::Provider::Ollama, model: "gemma3".into() };
        add_partner(&conn, &id, "Pint u?", &m, AT).unwrap();
        add_learner(&conn, &id, "Ik heb geld niet kaart.", AT).unwrap();
        add_feedback(&conn, &id, &Feedback { corrected: "Ik heb geen kaart.".into(), explanation_en: "Use geen.".into() }, &m, AT).unwrap();

        let req = partner_request(&get(&conn, &id).unwrap());
        assert!(req.tools.is_none(), "no second Coach call");
        let (role, last) = texts(&req).pop().unwrap();
        assert_eq!(role, ChatRole::User);
        assert!(last.contains("Ik heb geen kaart.") && last.contains("nudge"), "{last}");
    }
}

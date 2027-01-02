mod cards;
mod conversation;
mod db;
mod error;
mod evaluator;
mod langdata;
mod llm;
mod progress;
mod settings;

use cards::{Item, ItemEdit, Queue};
use conversation::{Conversation, Scenario, Summary};
use langdata::{Entry, LangData, Span};
use llm::{Agent, LlmSettings, ModelRef, Provider};
use rusqlite::Connection;
use serde::Serialize;
use settings::{Language, LanguageInfo, Settings, Theme};
use specta::Type;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use tauri::ipc::Channel;
use tauri::{Manager, State};
use tauri_specta::Event;

// ponytail: one connection behind a global lock; a pool if commands ever contend.
struct Db(Mutex<Connection>);

/// The language data files, opened on first use. Lock order: Db, then Data.
struct Data {
    dir: PathBuf,
    open: Mutex<HashMap<Language, LangData>>,
}

type CmdResult<T> = Result<T, String>;

fn with_db<T>(db: &State<Db>, f: impl FnOnce(&Connection) -> error::Result<T>) -> CmdResult<T> {
    let conn = db.0.lock().map_err(|e| e.to_string())?;
    f(&conn).map_err(|e| e.to_string())
}

fn with_data<T>(data: &State<Data>, language: Language, f: impl FnOnce(&LangData) -> error::Result<T>) -> CmdResult<T> {
    let mut open = data.open.lock().map_err(|e| e.to_string())?;
    let d = match open.entry(language) {
        std::collections::hash_map::Entry::Occupied(e) => e.into_mut(),
        std::collections::hash_map::Entry::Vacant(v) => {
            let path = data.dir.join(format!("{}.sqlite", language.code()));
            v.insert(LangData::open(&path, language).map_err(|e| {
                format!("couldn't open the language data at {}: {e}. Build it with scripts/build_langdata.py.", path.display())
            })?)
        }
    };
    f(d).map_err(|e| e.to_string())
}

/// Opens the language's data and, once, prunes a Starter deck imported whole before it was drawn lazily.
fn with_cards<T>(db: &State<Db>, data: &State<Data>, language: Language, f: impl FnOnce(&Connection, &LangData) -> error::Result<T>) -> CmdResult<T> {
    with_db(db, |c| {
        with_data(data, language, |d| {
            cards::prune_starter(c, d, language)?;
            f(c, d)
        })
        .map_err(error::Error::Invalid)
    })
}

#[tauri::command]
fn set_daily_targets(db: State<Db>, language: Language, daily_goal: u32, new_card_limit: u32) -> CmdResult<()> {
    with_db(&db, |c| settings::set_daily_targets(c, language, daily_goal, new_card_limit, &cards::now(c)?))
}

#[tauri::command]
fn review_next(db: State<Db>, data: State<Data>, language: Language) -> CmdResult<Queue> {
    with_cards(&db, &data, language, |c, d| cards::next_card(c, d, language, &cards::now(c)?))
}

#[tauri::command]
fn rate_card(db: State<Db>, card_id: String, rating: u8) -> CmdResult<()> {
    with_db(&db, |c| cards::rate(c, &card_id, rating, &cards::now(c)?))
}

/// Today-only shortcuts from the "All done" screen.
#[tauri::command]
fn add_extras(db: State<Db>, language: Language, new_cards: u32, ahead: u32) -> CmdResult<()> {
    with_db(&db, |c| cards::add_extras(c, language, new_cards, ahead, &cards::now(c)?))
}

/// The Progress screen's numbers, computed from the log when it opens.
#[tauri::command]
fn progress(db: State<Db>, language: Language) -> CmdResult<progress::Progress> {
    with_db(&db, |c| progress::stats(c, language, &cards::now(c)?))
}

#[tauri::command]
fn list_items(db: State<Db>, data: State<Data>, language: Language) -> CmdResult<Vec<Item>> {
    with_cards(&db, &data, language, |c, _| cards::list_items(c, language))
}

#[tauri::command]
fn get_item(db: State<Db>, id: String) -> CmdResult<Item> {
    with_db(&db, |c| cards::get_item(c, &id))
}

#[tauri::command]
fn update_item(db: State<Db>, id: String, edit: ItemEdit) -> CmdResult<()> {
    with_db(&db, |c| cards::update_item(c, &id, &edit))
}

#[tauri::command]
fn set_suspended(db: State<Db>, id: String, suspended: bool) -> CmdResult<()> {
    with_db(&db, |c| cards::set_suspended(c, &id, suspended))
}

#[tauri::command]
fn delete_item(db: State<Db>, id: String) -> CmdResult<()> {
    with_db(&db, |c| cards::delete_item(c, &id, &cards::now(c)?))
}

#[tauri::command]
fn add_word(db: State<Db>, data: State<Data>, language: Language, headword: String) -> CmdResult<String> {
    with_cards(&db, &data, language, |c, d| cards::add_word(c, d, language, &headword, cards::Origin::Dictionary))
}

#[tauri::command]
fn tokenise(data: State<Data>, language: Language, text: String) -> CmdResult<Vec<Span>> {
    with_data(&data, language, |d| Ok(d.tokenise(&text)?))
}

#[derive(Serialize, Type)]
#[serde(rename_all = "camelCase")]
struct Lookup {
    entries: Vec<Entry>,
    /// The existing Word for this headword, if any.
    word_id: Option<String>,
}

/// A click on a word: its dictionary entries. A click on an existing Word logs a signal.
#[tauri::command]
fn look_up(db: State<Db>, data: State<Data>, language: Language, headword: String) -> CmdResult<Lookup> {
    // Through `with_cards`, so an old import is pruned before a lookup signal could keep its Word.
    with_cards(&db, &data, language, |c, d| {
        Ok(Lookup { word_id: cards::log_lookup(c, language, &headword, &cards::now(c)?)?, entries: d.lookup(&headword)? })
    })
}

/// The one `genai` client; it holds no keys, each call brings its own.
struct Llm(genai::Client);

#[tauri::command]
fn llm_settings(db: State<Db>) -> CmdResult<LlmSettings> {
    with_db(&db, llm::settings)
}

/// Stores the key in the Keychain; it never comes back to JS. The Keychain may prompt, so it runs outside the DB lock.
#[tauri::command]
fn set_provider_key(db: State<Db>, provider: Provider, key: String) -> CmdResult<()> {
    if provider.is_local() {
        return Err(format!("{provider:?} runs locally and takes a URL, not a key"));
    }
    llm::keychain_set(provider, &key).map_err(|e| e.to_string())?;
    with_db(&db, |c| llm::mark_key_set(c, provider))
}

#[tauri::command]
fn set_provider_url(db: State<Db>, provider: Provider, url: String) -> CmdResult<()> {
    with_db(&db, |c| llm::set_base_url(c, provider, &url))
}

#[tauri::command]
fn remove_provider(db: State<Db>, provider: Provider) -> CmdResult<()> {
    if !provider.is_local() {
        llm::keychain_delete(provider).map_err(|e| e.to_string())?;
    }
    with_db(&db, |c| llm::remove_provider(c, provider))
}

/// `None` clears an agent's override, so it uses the Default model again.
#[tauri::command]
fn set_model(db: State<Db>, agent: Agent, model: Option<ModelRef>) -> CmdResult<()> {
    with_db(&db, |c| llm::set_model(c, agent, model.as_ref()))
}

/// Suggestions for the model id field, fetched from the Provider.
#[tauri::command]
async fn list_models(db: State<'_, Db>, client: State<'_, Llm>, provider: Provider) -> CmdResult<Vec<String>> {
    let t = with_db(&db, |c| llm::target(c, ModelRef { provider, model: String::new() }))?;
    let t = t.with_key(llm::keychain_get).map_err(|e| e.to_string())?; // after the DB lock: the Keychain may prompt
    llm::model_names(&client.0, &t).await.map_err(|e| e.to_string())
}

/// One tiny call with the agent's model, streamed over `on_chunk`. Returns the model it used.
#[tauri::command]
async fn test_model(db: State<'_, Db>, client: State<'_, Llm>, agent: Agent, on_chunk: Channel<String>) -> CmdResult<ModelRef> {
    let t = with_db(&db, |c| llm::resolve(c, agent))?;
    let t = t.with_key(llm::keychain_get).map_err(|e| e.to_string())?; // after the DB lock: the Keychain may prompt
    llm::test(&client.0, &t, |chunk| {
        let _ = on_chunk.send(chunk.to_string());
    })
    .await
    .map_err(|e| e.to_string())?;
    Ok(t.model)
}

#[tauri::command]
fn list_conversations(db: State<Db>, language: Language) -> CmdResult<Vec<Summary>> {
    with_db(&db, |c| conversation::list(c, language))
}

#[tauri::command]
fn get_conversation(db: State<Db>, id: String) -> CmdResult<Conversation> {
    with_db(&db, |c| conversation::get(c, &id))
}

/// Adds a call target's key, read after the DB lock is released: the Keychain may prompt.
fn keyed(target: llm::CallTarget) -> CmdResult<llm::CallTarget> {
    target.with_key(llm::keychain_get).map_err(|e| e.to_string())
}

/// 3 topic suggestions from the Level and the last 10 Scenarios. Not saved.
#[tauri::command]
async fn suggest_topics(db: State<'_, Db>, client: State<'_, Llm>, language: Language) -> CmdResult<Vec<String>> {
    let (t, (req, opts)) = with_db(&db, |c| {
        let recent = conversation::recent_scenarios(c, language)?;
        Ok((llm::resolve(c, Agent::Default)?, conversation::suggest_request(language, &settings::level(c, language)?, &recent)))
    })?;
    let raw = llm::chat(&client.0, &keyed(t)?, req, opts).await.map_err(|e| e.to_string())?;
    conversation::parse_topics(&raw).map_err(|e| e.to_string())
}

/// Turns a topic into a Scenario the Learner can edit before starting. Not saved.
#[tauri::command]
async fn make_scenario(db: State<'_, Db>, client: State<'_, Llm>, language: Language, topic: String, context: String) -> CmdResult<Scenario> {
    if topic.trim().is_empty() {
        return Err("enter a topic".into());
    }
    let (t, (req, opts)) = with_db(&db, |c| {
        Ok((llm::resolve(c, Agent::Default)?, conversation::scenario_request(language, &settings::level(c, language)?, &topic, &context)))
    })?;
    let raw = llm::chat(&client.0, &keyed(t)?, req, opts).await.map_err(|e| e.to_string())?;
    conversation::parse_scenario(&raw).map_err(|e| e.to_string())
}

#[tauri::command]
fn start_conversation(db: State<Db>, language: Language, topic: String, scenario: Scenario) -> CmdResult<String> {
    with_db(&db, |c| conversation::start(c, language, &topic, &scenario, &cards::now(c)?))
}

/// What the Partner's turn streams to the Conversation screen.
#[derive(Serialize, Clone, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum TurnEvent {
    /// More of the Partner's reply.
    Chunk { text: String },
    /// The Coach's Feedback, now saved. The Partner's nudge streams next, so drop what streamed before it.
    Feedback,
}

/// The Partner's next reply, streamed over `on_event`. With `text`, saves it as the Learner's message first;
/// without, answers a message still waiting for its reply, or opens the Conversation. If the Partner calls
/// the Coach, its Feedback is saved before the nudge. Failures leave the Learner's message waiting: nothing
/// falls back.
#[tauri::command]
async fn partner_turn(
    db: State<'_, Db>,
    data: State<'_, Data>,
    client: State<'_, Llm>,
    id: String,
    text: Option<String>,
    app: tauri::AppHandle,
    on_event: Channel<TurnEvent>,
) -> CmdResult<()> {
    let (conv, partner, coach) = with_db(&db, |c| {
        // Saved before anything can fail, so a missing model doesn't lose what the Learner typed: Retry sends it.
        if let Some(text) = &text {
            conversation::add_learner(c, &id, text, &cards::now(c)?)?;
        }
        let conv = conversation::get(c, &id)?;
        if !conv.awaiting_partner {
            return Err(error::Error::Invalid("it's your turn: the Partner has already replied".into()));
        }
        Ok((conv, llm::resolve(c, Agent::Partner)?, llm::resolve(c, Agent::Coach)?))
    })?;
    let partner = keyed(partner)?;
    let err = |e: error::Error| e.to_string();
    let send = |text: &str| {
        let _ = on_event.send(TurnEvent::Chunk { text: text.to_string() });
    };
    let req = conversation::partner_request(&conv);
    let (mut reply, end) = llm::stream_end(&client.0, &partner, req.clone(), conversation::partner_options(), send).await.map_err(err)?;
    if conversation::called_coach(&end) {
        let coach = keyed(coach)?;
        let raw = llm::run_tools(&client.0, &coach, conversation::coach_request(&conv), conversation::coach_options(), |call| {
            with_data(&data, conv.language, |d| Ok(conversation::coach_tool(d, &conv, &call.fn_name, &call.fn_arguments)))
                .unwrap_or_else(|e| format!("rejected: {e}"))
        })
        .await
        .map_err(err)?;
        let feedback = conversation::parse_feedback(&raw).map_err(err)?;
        with_db(&db, |c| conversation::add_feedback(c, &id, &feedback, &coach.model, &cards::now(c)?))?;
        let _ = on_event.send(TurnEvent::Feedback);
        let req = conversation::with_coach_answer(req, &end, &feedback);
        reply = llm::stream(&client.0, &partner, req, conversation::partner_options(), send).await.map_err(err)?;
    }
    if reply.trim().is_empty() {
        return Err(format!("{} sent an empty reply", partner.model.model));
    }
    with_db(&db, |c| conversation::add_partner(c, &id, &reply, &partner.model, &cards::now(c)?))?;
    // After the reply, so the Evaluator sees the turn's Feedback and never holds up the Partner.
    tauri::async_runtime::spawn(evaluate_turn(app, id));
    Ok(())
}

/// The Evaluator has finished a turn of this Conversation: its Proposals may have changed.
#[derive(Serialize, serde::Deserialize, Clone, Type, tauri_specta::Event)]
#[serde(rename_all = "camelCase")]
struct Evaluated {
    conversation_id: String,
}

/// Runs the Evaluator on the Conversation's latest Learner message, if it hasn't been judged, in the
/// background. Each outcome is recorded; a turn that fails twice is marked "not evaluated".
// ponytail: a turn whose run the app closed during, or whose Conversation couldn't be read, is never judged;
// re-run unjudged turns on open if that matters.
async fn evaluate_turn(app: tauri::AppHandle, id: String) {
    let (db, data, client) = (app.state::<Db>(), app.state::<Data>(), app.state::<Llm>());
    let found = with_db(&db, |c| {
        let conv = conversation::get(c, &id)?;
        let Some(message_id) = evaluator::to_evaluate(c, &conv)? else { return Ok(None) };
        Ok(Some((llm::resolve(c, Agent::Evaluator), conv, message_id)))
    });
    let Ok(Some((target, conv, message_id))) = found else { return };
    let mut model = None;
    let outcome = async {
        let t = target?.with_key(llm::keychain_get)?; // after the DB lock: the Keychain may prompt
        model = Some(t.model.clone());
        let caller = llm::Caller::new(&client.0, &t, evaluator::options()).await?;
        let mut run = evaluator::Run::new(message_id.clone());
        let tool = |call: &genai::chat::ToolCall| {
            with_cards(&db, &data, conv.language, |c, d| {
                Ok(evaluator::run_tool(c, d, &conv, &mut run, &call.fn_name, &call.fn_arguments, &cards::now(c)?))
            })
            .unwrap_or_else(|e| format!("rejected: {e}"))
        };
        evaluator::evaluate(|r| caller.call(r), &t.model.model, evaluator::request(&conv, &message_id)?, tool).await
    }
    .await;
    let _ = with_db(&db, |c| evaluator::finish(c, &message_id, model.as_ref(), &outcome, &cards::now(c)?));
    let _ = Evaluated { conversation_id: id }.emit(&app);
}

/// The Conversation's Proposals, newest first, and its turns marked "not evaluated".
#[tauri::command]
fn get_proposals(db: State<Db>, id: String) -> CmdResult<evaluator::Proposals> {
    with_db(&db, |c| evaluator::proposals(c, &id))
}

/// Accepts a Proposal, creating its Item (Origin: evaluator). Returns the Item's id.
#[tauri::command]
fn accept_proposal(db: State<Db>, data: State<Data>, id: String) -> CmdResult<String> {
    let language = with_db(&db, |c| evaluator::language_of(c, &id))?;
    with_cards(&db, &data, language, |c, d| evaluator::accept(c, d, &id))
}

/// Dismisses a Proposal: it never becomes an Item.
#[tauri::command]
fn dismiss_proposal(db: State<Db>, id: String) -> CmdResult<()> {
    with_db(&db, |c| evaluator::dismiss(c, &id))
}

#[tauri::command]
fn languages() -> Vec<LanguageInfo> {
    settings::languages()
}

#[tauri::command]
fn get_settings(db: State<Db>) -> CmdResult<Settings> {
    with_db(&db, |c| Ok(settings::get(c)?))
}

#[tauri::command]
fn set_active_language(db: State<Db>, language: Language) -> CmdResult<()> {
    with_db(&db, |c| settings::set_active_language(c, language))
}

#[tauri::command]
fn set_theme(db: State<Db>, theme: Theme) -> CmdResult<()> {
    with_db(&db, |c| Ok(settings::set_theme(c, theme)?))
}

#[tauri::command]
fn set_level(db: State<Db>, language: Language, level: String) -> CmdResult<()> {
    with_db(&db, |c| settings::set_level(c, language, &level))
}

#[tauri::command]
fn set_pinyin(db: State<Db>, language: Language, on: bool) -> CmdResult<()> {
    with_db(&db, |c| Ok(settings::set_pinyin(c, language, on)?))
}

fn specta_builder() -> tauri_specta::Builder<tauri::Wry> {
    tauri_specta::Builder::<tauri::Wry>::new().commands(tauri_specta::collect_commands![
        languages,
        get_settings,
        set_active_language,
        set_theme,
        set_level,
        set_pinyin,
        set_daily_targets,
        review_next,
        rate_card,
        add_extras,
        progress,
        list_items,
        get_item,
        update_item,
        set_suspended,
        delete_item,
        add_word,
        tokenise,
        look_up,
        llm_settings,
        set_provider_key,
        set_provider_url,
        remove_provider,
        set_model,
        list_models,
        test_model,
        list_conversations,
        get_conversation,
        suggest_topics,
        make_scenario,
        start_conversation,
        partner_turn,
        get_proposals,
        accept_proposal,
        dismiss_proposal,
    ])
    .events(tauri_specta::collect_events![Evaluated])
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    builder
        .export(specta_typescript::Typescript::default(), "../src/bindings.ts")
        .expect("failed to export TypeScript bindings");

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app).expect("events mount once");
            let dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&dir)?;
            app.manage(Db(Mutex::new(db::open(&dir.join("harness.db"))?)));
            // Shipped next to the app as resources; in development, read where the build script puts them.
            let data_dir = if cfg!(debug_assertions) {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("data")
            } else {
                app.path().resource_dir()?.join("data")
            };
            app.manage(Data { dir: data_dir, open: Mutex::new(HashMap::new()) });
            app.manage(Llm(genai::Client::new()?));
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    /// Regenerates `src/bindings.ts` without launching the app (`cargo test export_bindings`).
    #[test]
    fn export_bindings() {
        super::specta_builder()
            .export(specta_typescript::Typescript::default(), "../src/bindings.ts")
            .unwrap();
    }
}

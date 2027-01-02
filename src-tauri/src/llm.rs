//! LLM Providers, model choices and the one `genai` client every call goes through (ADR 0004).
//! Keys live in the macOS Keychain; the DB records only which Providers are set up.

use crate::error::{Error, Result};
use rusqlite::{Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use specta::Type;
use genai::adapter::AdapterKind;
use futures_util::StreamExt;
use genai::chat::{ChatMessage, ChatOptions, ChatRequest, ChatResponse, ChatResponseFormat, ChatStreamEvent, StreamEnd, ToolCall, ToolResponse};
use genai::resolver::{AuthData, Endpoint};
use genai::{Client, ModelIden, ServiceTarget};

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    OpenAi,
    Anthropic,
    Google,
    OpenRouter,
    Ollama,
    LmStudio,
}

impl Provider {
    pub const ALL: [Provider; 6] =
        [Provider::OpenAi, Provider::Anthropic, Provider::Google, Provider::OpenRouter, Provider::Ollama, Provider::LmStudio];

    /// Also the Keychain account name.
    pub fn code(self) -> &'static str {
        match self {
            Provider::OpenAi => "openai",
            Provider::Anthropic => "anthropic",
            Provider::Google => "google",
            Provider::OpenRouter => "openrouter",
            Provider::Ollama => "ollama",
            Provider::LmStudio => "lmstudio",
        }
    }

    pub fn from_code(code: &str) -> Option<Provider> {
        Provider::ALL.into_iter().find(|p| p.code() == code)
    }

    /// Local Providers are set up by a base URL and take no key.
    pub fn is_local(self) -> bool {
        self.default_url().is_some()
    }

    pub fn default_url(self) -> Option<&'static str> {
        match self {
            Provider::Ollama => Some("http://localhost:11434"),
            Provider::LmStudio => Some("http://localhost:1234/v1"),
            _ => None,
        }
    }
}

#[derive(Serialize, Deserialize, Type, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Agent {
    /// The Default model, also used for topic suggestions and Scenario setup.
    Default,
    Partner,
    Coach,
    Evaluator,
    Tutor,
}

impl Agent {
    pub const ALL: [Agent; 5] = [Agent::Default, Agent::Partner, Agent::Coach, Agent::Evaluator, Agent::Tutor];

    fn code(self) -> &'static str {
        match self {
            Agent::Default => "default",
            Agent::Partner => "partner",
            Agent::Coach => "coach",
            Agent::Evaluator => "evaluator",
            Agent::Tutor => "tutor",
        }
    }
}

/// A Provider plus a free-text model id: what a call uses, and what gets recorded with its result.
#[derive(Serialize, Deserialize, Type, Clone, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ModelRef {
    pub provider: Provider,
    pub model: String,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ProviderStatus {
    pub provider: Provider,
    pub set_up: bool,
    /// Local Providers only: the saved URL, or the default before it's set up.
    pub base_url: Option<String>,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgentModel {
    pub agent: Agent,
    /// The Learner's choice for this agent; `None` means it uses the Default model.
    pub chosen: Option<ModelRef>,
    /// What the agent's next call would use, if its Provider is set up.
    pub effective: Option<ModelRef>,
}

#[derive(Serialize, Type, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LlmSettings {
    pub providers: Vec<ProviderStatus>,
    pub models: Vec<AgentModel>,
}

/// `None` if the Provider isn't set up; `Some(base_url)` (always `Some` for local Providers) if it is.
fn setup(conn: &Connection, provider: Provider) -> Result<Option<Option<String>>> {
    Ok(conn
        .query_row("SELECT base_url FROM providers WHERE provider = ?1", [provider.code()], |r| r.get(0))
        .optional()?)
}

fn chosen(conn: &Connection, agent: Agent) -> Result<Option<ModelRef>> {
    let row: Option<(String, String)> = conn
        .query_row("SELECT provider, model FROM models WHERE agent = ?1", [agent.code()], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?;
    Ok(row.and_then(|(p, model)| Some(ModelRef { provider: Provider::from_code(&p)?, model })))
}

pub fn settings(conn: &Connection) -> Result<LlmSettings> {
    let providers = Provider::ALL
        .into_iter()
        .map(|provider| {
            let row = setup(conn, provider)?;
            Ok(ProviderStatus {
                provider,
                set_up: row.is_some(),
                base_url: row.flatten().or(provider.default_url().map(String::from)),
            })
        })
        .collect::<Result<_>>()?;
    let models = Agent::ALL
        .into_iter()
        .map(|agent| Ok(AgentModel { agent, chosen: chosen(conn, agent)?, effective: model_for(conn, agent)? }))
        .collect::<Result<_>>()?;
    Ok(LlmSettings { providers, models })
}

/// Records that a cloud Provider has a key. The caller has already stored the key in the Keychain.
pub fn mark_key_set(conn: &Connection, provider: Provider) -> Result<()> {
    if provider.is_local() {
        return Err(Error::Invalid(format!("{provider:?} runs locally and takes a URL, not a key")));
    }
    conn.execute("INSERT OR IGNORE INTO providers (provider) VALUES (?1)", [provider.code()])?;
    Ok(())
}

/// Sets up a local Provider at `url`.
pub fn set_base_url(conn: &Connection, provider: Provider, url: &str) -> Result<()> {
    if !provider.is_local() {
        return Err(Error::Invalid(format!("{provider:?} takes a key, not a URL")));
    }
    let url = url.trim();
    let host = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://"));
    if host.is_none_or(str::is_empty) {
        return Err(Error::Invalid(format!("{url:?} isn't a URL: start it with http:// or https://")));
    }
    conn.execute(
        "INSERT INTO providers (provider, base_url) VALUES (?1, ?2) ON CONFLICT DO UPDATE SET base_url = excluded.base_url",
        [provider.code(), url],
    )?;
    Ok(())
}

pub fn remove_provider(conn: &Connection, provider: Provider) -> Result<()> {
    conn.execute("DELETE FROM providers WHERE provider = ?1", [provider.code()])?;
    Ok(())
}

/// Sets `agent`'s model, or with `None` clears it (an agent then falls back to the Default model).
pub fn set_model(conn: &Connection, agent: Agent, model: Option<&ModelRef>) -> Result<()> {
    let Some(ModelRef { provider, model }) = model else {
        conn.execute("DELETE FROM models WHERE agent = ?1", [agent.code()])?;
        return Ok(());
    };
    let model = model.trim();
    if model.is_empty() {
        return Err(Error::Invalid("enter a model id".into()));
    }
    if setup(conn, *provider)?.is_none() {
        return Err(Error::Invalid(format!("set up {provider:?} before picking one of its models")));
    }
    conn.execute(
        "INSERT INTO models (agent, provider, model) VALUES (?1, ?2, ?3)
         ON CONFLICT DO UPDATE SET provider = excluded.provider, model = excluded.model",
        [agent.code(), provider.code(), model],
    )?;
    Ok(())
}

/// What `agent`'s next call uses: its override, else the Default model, as long as that Provider is set up.
/// Read on every call, so a change applies from the next call on.
pub fn model_for(conn: &Connection, agent: Agent) -> Result<Option<ModelRef>> {
    let Some(m) = chosen(conn, agent)?.map_or_else(|| chosen(conn, Agent::Default), |m| Ok(Some(m)))? else {
        return Ok(None);
    };
    Ok(setup(conn, m.provider)?.map(|_| m))
}

/// Everything one call needs, read from the DB and then the Keychain before any `await`.
#[derive(Debug)]
pub struct CallTarget {
    /// Recorded with every result.
    pub model: ModelRef,
    kind: AdapterKind,
    /// Overrides genai's default endpoint: local Providers only. Ends in `/`.
    endpoint: Option<String>,
    auth: AuthData,
}

/// The target for `agent`'s next call, still without its key: see [`CallTarget::with_key`].
pub fn resolve(conn: &Connection, agent: Agent) -> Result<CallTarget> {
    let Some(model) = model_for(conn, agent)? else {
        return Err(Error::Invalid("Set up a model in Settings".into()));
    };
    target(conn, model)
}

/// The target for a call to `model` on a set-up Provider, still without its key.
pub fn target(conn: &Connection, model: ModelRef) -> Result<CallTarget> {
    let Some(base_url) = setup(conn, model.provider)? else {
        return Err(Error::Invalid(format!("{:?} isn't set up: set it up in Settings", model.provider)));
    };
    if let Some(url) = base_url {
        let endpoint = Some(format!("{}/", url.trim_end_matches('/')));
        return Ok(match model.provider {
            Provider::Ollama => CallTarget { kind: AdapterKind::Ollama, endpoint, auth: AuthData::None, model },
            // genai's OpenAI adapter insists on a key; LM Studio ignores it.
            _ => CallTarget { kind: AdapterKind::OpenAI, endpoint, auth: AuthData::Key("lm-studio".into()), model },
        });
    }
    let kind = match model.provider {
        // gpt-5 and later go to the Responses API, as genai routes them by name.
        Provider::OpenAi => AdapterKind::from_model(&model.model)
            .ok()
            .filter(|k| *k == AdapterKind::OpenAIResp)
            .unwrap_or(AdapterKind::OpenAI),
        Provider::Anthropic => AdapterKind::Anthropic,
        Provider::Google => AdapterKind::Gemini,
        _ => AdapterKind::OpenRouter,
    };
    Ok(CallTarget { kind, endpoint: None, auth: AuthData::None, model })
}

impl CallTarget {
    /// Adds a cloud Provider's key, read by `key` from the Keychain. The Keychain may prompt, so call this
    /// after releasing the DB lock. Local Providers need no key.
    pub fn with_key(mut self, key: impl FnOnce(Provider) -> Result<Option<String>>) -> Result<CallTarget> {
        if self.model.provider.is_local() {
            return Ok(self);
        }
        let Some(k) = key(self.model.provider)? else {
            return Err(Error::Invalid(format!("No {:?} key in the Keychain: add it again in Settings", self.model.provider)));
        };
        self.auth = AuthData::Key(k);
        Ok(self)
    }
}

const KEYCHAIN_SERVICE: &str = "language-learning-harness";

fn keychain(provider: Provider) -> Result<keyring::Entry> {
    keyring::Entry::new(KEYCHAIN_SERVICE, provider.code()).map_err(|e| Error::Invalid(format!("Keychain: {e}")))
}

pub fn keychain_get(provider: Provider) -> Result<Option<String>> {
    match keychain(provider)?.get_password() {
        Ok(k) => Ok(Some(k)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(Error::Invalid(format!("Keychain: {e}"))),
    }
}

pub fn keychain_set(provider: Provider, key: &str) -> Result<()> {
    let key = key.trim();
    if key.is_empty() {
        return Err(Error::Invalid("enter a key".into()));
    }
    keychain(provider)?.set_password(key).map_err(|e| Error::Invalid(format!("Keychain: {e}")))
}

pub fn keychain_delete(provider: Provider) -> Result<()> {
    match keychain(provider)?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(Error::Invalid(format!("Keychain: {e}"))),
    }
}

fn call_error(e: genai::Error) -> Error {
    Error::Invalid(plain_error(&e.to_string()))
}

/// Known Provider failures in plain words; anything else passes through as is.
fn plain_error(raw: &str) -> String {
    let plain = if raw.contains("No endpoints found") {
        "No OpenRouter server for this model supports what this call needs under your OpenRouter privacy settings. Pick another model, or allow more servers in OpenRouter's privacy settings."
    } else if raw.contains("'401") {
        "The Provider rejected the API key. Check it in Settings."
    } else if raw.contains("'402") {
        "The Provider account is out of credit."
    } else if raw.contains("'429") {
        "The Provider is limiting requests, or the account is out of quota. Wait a moment and retry."
    } else if raw.contains("error sending request") || raw.contains("Connection refused") {
        "Couldn't reach the Provider. Check your connection, or that Ollama or LM Studio is running."
    } else {
        return raw.to_string();
    };
    plain.to_string()
}

async fn service_target(client: &Client, t: &CallTarget) -> Result<ServiceTarget> {
    let mut st = client.resolve_service_target(ModelIden::new(t.kind, t.model.model.as_str())).await.map_err(call_error)?;
    if let Some(e) = &t.endpoint {
        st.endpoint = Endpoint::from_owned(e.as_str());
    }
    st.auth = t.auth.clone();
    Ok(st)
}

/// Streams a reply, passing each text chunk to `on_chunk`, and returns the whole text.
pub async fn stream(client: &Client, t: &CallTarget, req: ChatRequest, opts: ChatOptions, on_chunk: impl FnMut(&str)) -> Result<String> {
    Ok(stream_end(client, t, req, opts, on_chunk).await?.0)
}

/// Like [`stream`], and also returns the stream's end, which holds any tool calls when the options
/// ask to capture them.
pub async fn stream_end(
    client: &Client,
    t: &CallTarget,
    req: ChatRequest,
    opts: ChatOptions,
    mut on_chunk: impl FnMut(&str),
) -> Result<(String, StreamEnd)> {
    let opts = options_for(t.kind, opts);
    let res = client.exec_chat_stream(service_target(client, t).await?, req, Some(&opts)).await.map_err(call_error)?;
    let mut stream = res.stream;
    let mut text = String::new();
    let mut end = StreamEnd::default();
    while let Some(event) = stream.next().await {
        match event.map_err(call_error)? {
            ChatStreamEvent::Chunk(c) => {
                on_chunk(&c.content);
                text.push_str(&c.content);
            }
            ChatStreamEvent::End(e) => end = e,
            _ => {}
        }
    }
    Ok((text, end))
}

/// One call, not streamed: returns its text.
pub async fn chat(client: &Client, t: &CallTarget, req: ChatRequest, opts: ChatOptions) -> Result<String> {
    let opts = options_for(t.kind, opts);
    let res = client.exec_chat(service_target(client, t).await?, req, Some(&opts)).await.map_err(call_error)?;
    Ok(res.first_text().unwrap_or_default().to_string())
}

/// Most rounds of tool calls an agent gets before its run counts as failed.
const MAX_TOOL_ROUNDS: usize = 8;

/// Calls the model until it answers without tool calls, running each call with `run_tool`. Returns the answer.
pub async fn run_tools(
    client: &Client,
    t: &CallTarget,
    req: ChatRequest,
    opts: ChatOptions,
    run_tool: impl FnMut(&ToolCall) -> String,
) -> Result<String> {
    let caller = Caller::new(client, t, opts).await?;
    tool_loop(|r| caller.call(r), &t.model.model, req, run_tool).await
}

/// One model, ready to answer requests one at a time.
pub struct Caller<'a> {
    client: &'a Client,
    st: ServiceTarget,
    opts: ChatOptions,
}

impl<'a> Caller<'a> {
    pub async fn new(client: &'a Client, t: &CallTarget, opts: ChatOptions) -> Result<Caller<'a>> {
        Ok(Caller { client, st: service_target(client, t).await?, opts: options_for(t.kind, opts) })
    }

    pub async fn call(&self, req: ChatRequest) -> Result<ChatResponse> {
        self.client.exec_chat(self.st.clone(), req, Some(&self.opts)).await.map_err(call_error)
    }
}

/// [`run_tools`] over any model: `call` answers one request. Tests pass a fake one.
pub async fn tool_loop<F: Future<Output = Result<ChatResponse>>>(
    mut call: impl FnMut(ChatRequest) -> F,
    model: &str,
    mut req: ChatRequest,
    mut run_tool: impl FnMut(&ToolCall) -> String,
) -> Result<String> {
    for _ in 0..MAX_TOOL_ROUNDS {
        let res = call(req.clone()).await?;
        let calls: Vec<ToolCall> = res.tool_calls().into_iter().cloned().collect();
        if calls.is_empty() {
            return Ok(res.first_text().unwrap_or_default().to_string());
        }
        let answers: Vec<ToolResponse> = calls.iter().map(|c| ToolResponse::from_tool_call(c, run_tool(c))).collect();
        req = req.append_message(res.into_assistant_message_for_tool_use().expect("has tool calls")).append_message(ChatMessage::from(answers));
    }
    Err(Error::Invalid(format!("{model} kept calling tools without answering")))
}

/// The Test button's one tiny call.
pub async fn test(client: &Client, t: &CallTarget, on_chunk: impl FnMut(&str)) -> Result<String> {
    let req = ChatRequest::from_user("Reply with the single word OK.");
    stream(client, t, req, ChatOptions::default().with_max_tokens(64), on_chunk).await
}

/// Model ids the Provider offers, as suggestions for the free-text field.
pub async fn model_names(client: &Client, t: &CallTarget) -> Result<Vec<String>> {
    let st = service_target(client, t).await?;
    let mut names = client.all_model_names(t.kind, (st.endpoint, st.auth)).await.map_err(call_error)?;
    names.sort();
    Ok(names)
}

/// Provider-specific request tweaks every call gets.
fn options_for(kind: AdapterKind, opts: ChatOptions) -> ChatOptions {
    if kind == AdapterKind::OpenRouter && matches!(opts.response_format, Some(ChatResponseFormat::JsonSpec(_))) {
        // Otherwise OpenRouter may route to a backend that ignores the schema. require_parameters makes every
        // parameter mandatory, and some backends (Mistral's) take no temperature, so send none.
        let mut opts = opts.with_extra_body(serde_json::json!({"provider": {"require_parameters": true}}));
        opts.temperature = None;
        return opts;
    }
    opts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use genai::chat::JsonSpec;

    fn status(conn: &Connection, p: Provider) -> ProviderStatus {
        settings(conn).unwrap().providers.into_iter().find(|s| s.provider == p).unwrap()
    }

    #[test]
    fn provider_errors_read_in_plain_words() {
        let or = "Web call failed for model 'm (adapter: OpenRouter)'. Cause: Request failed with status code '404 Not Found'. Response body: {\"error\":{\"message\":\"No endpoints found that can handle the requested parameters.\"}}";
        assert!(plain_error(or).contains("privacy settings"), "{}", plain_error(or));
        assert!(plain_error("status code '401 Unauthorized'").contains("API key"));
        assert_eq!(plain_error("status code '403 Forbidden': flagged"), "status code '403 Forbidden': flagged", "403 is often not the key");
        assert!(plain_error("status code '402 Payment Required'").contains("credit"));
        assert!(plain_error("status code '429 Too Many Requests'").contains("Wait"));
        assert!(plain_error("error sending request: Connection refused").contains("reach"));
        assert_eq!(plain_error("something else"), "something else");
    }

    #[test]
    fn nothing_is_set_up_on_a_fresh_db() {
        let conn = db::open_in_memory().unwrap();
        let s = settings(&conn).unwrap();
        assert!(s.providers.iter().all(|p| !p.set_up));
        assert!(s.models.iter().all(|m| m.chosen.is_none() && m.effective.is_none()));
        assert_eq!(status(&conn, Provider::Ollama).base_url.as_deref(), Some("http://localhost:11434"));
        assert_eq!(status(&conn, Provider::LmStudio).base_url.as_deref(), Some("http://localhost:1234/v1"));
        assert_eq!(status(&conn, Provider::OpenAi).base_url, None);
    }

    #[test]
    fn providers_are_set_up_by_a_key_or_a_url_and_can_be_removed() {
        let conn = db::open_in_memory().unwrap();
        mark_key_set(&conn, Provider::Anthropic).unwrap();
        set_base_url(&conn, Provider::Ollama, "http://192.168.1.5:11434").unwrap();
        assert!(status(&conn, Provider::Anthropic).set_up);
        let ollama = status(&conn, Provider::Ollama);
        assert!(ollama.set_up);
        assert_eq!(ollama.base_url.as_deref(), Some("http://192.168.1.5:11434"));

        remove_provider(&conn, Provider::Ollama).unwrap();
        let ollama = status(&conn, Provider::Ollama);
        assert!(!ollama.set_up);
        assert_eq!(ollama.base_url.as_deref(), Some("http://localhost:11434"), "back to the default");
    }

    #[test]
    fn keys_are_for_cloud_providers_and_urls_for_local_ones() {
        let conn = db::open_in_memory().unwrap();
        assert!(mark_key_set(&conn, Provider::Ollama).is_err());
        assert!(set_base_url(&conn, Provider::OpenAi, "http://localhost:1").is_err());
        assert!(set_base_url(&conn, Provider::LmStudio, "localhost:1234").is_err(), "needs a scheme");
        assert!(set_base_url(&conn, Provider::LmStudio, "  ").is_err());
        assert!(!status(&conn, Provider::LmStudio).set_up);
    }

    fn m(provider: Provider, model: &str) -> ModelRef {
        ModelRef { provider, model: model.into() }
    }

    #[test]
    fn agents_use_their_override_else_the_default_model() {
        let conn = db::open_in_memory().unwrap();
        mark_key_set(&conn, Provider::Google).unwrap();
        mark_key_set(&conn, Provider::Anthropic).unwrap();
        set_model(&conn, Agent::Default, Some(&m(Provider::Google, "gemini-flash"))).unwrap();
        set_model(&conn, Agent::Evaluator, Some(&m(Provider::Anthropic, "claude-haiku"))).unwrap();

        assert_eq!(model_for(&conn, Agent::Partner).unwrap(), Some(m(Provider::Google, "gemini-flash")));
        assert_eq!(model_for(&conn, Agent::Evaluator).unwrap(), Some(m(Provider::Anthropic, "claude-haiku")));

        // A change applies to the next call.
        set_model(&conn, Agent::Default, Some(&m(Provider::Google, "gemini-pro"))).unwrap();
        set_model(&conn, Agent::Evaluator, None).unwrap();
        assert_eq!(model_for(&conn, Agent::Evaluator).unwrap(), Some(m(Provider::Google, "gemini-pro")));
    }

    #[test]
    fn a_model_on_a_removed_provider_is_not_used_and_nothing_falls_back() {
        let conn = db::open_in_memory().unwrap();
        mark_key_set(&conn, Provider::Google).unwrap();
        mark_key_set(&conn, Provider::OpenAi).unwrap();
        set_model(&conn, Agent::Default, Some(&m(Provider::Google, "gemini-flash"))).unwrap();
        set_model(&conn, Agent::Partner, Some(&m(Provider::OpenAi, "gpt-mini"))).unwrap();
        remove_provider(&conn, Provider::OpenAi).unwrap();

        let partner = settings(&conn).unwrap().models.into_iter().find(|a| a.agent == Agent::Partner).unwrap();
        assert_eq!(partner.chosen, Some(m(Provider::OpenAi, "gpt-mini")), "the choice is kept");
        assert_eq!(partner.effective, None, "not silently swapped for the Default model");
    }

    #[test]
    fn a_model_needs_a_set_up_provider_and_an_id() {
        let conn = db::open_in_memory().unwrap();
        assert!(set_model(&conn, Agent::Default, Some(&m(Provider::OpenAi, "gpt-mini"))).is_err());
        set_base_url(&conn, Provider::Ollama, "http://localhost:11434").unwrap();
        assert!(set_model(&conn, Agent::Default, Some(&m(Provider::Ollama, " "))).is_err());
        set_model(&conn, Agent::Default, Some(&m(Provider::Ollama, " qwen3:8b "))).unwrap();
        assert_eq!(model_for(&conn, Agent::Tutor).unwrap(), Some(m(Provider::Ollama, "qwen3:8b")));
    }

    fn no_key(_: Provider) -> Result<Option<String>> {
        Ok(None)
    }

    #[test]
    fn with_no_model_a_call_asks_to_set_one_up_in_settings() {
        let conn = db::open_in_memory().unwrap();
        let err = resolve(&conn, Agent::Partner).unwrap_err().to_string();
        assert!(err.contains("Set up a model in Settings"), "{err}");
    }

    #[test]
    fn a_cloud_call_carries_the_keychain_key() {
        let conn = db::open_in_memory().unwrap();
        mark_key_set(&conn, Provider::Anthropic).unwrap();
        set_model(&conn, Agent::Default, Some(&m(Provider::Anthropic, "claude-haiku"))).unwrap();

        let t = resolve(&conn, Agent::Coach).unwrap().with_key(|p| Ok((p == Provider::Anthropic).then(|| "sk-ant".to_string()))).unwrap();
        assert_eq!(t.model, m(Provider::Anthropic, "claude-haiku"));
        assert_eq!(t.kind, AdapterKind::Anthropic);
        assert_eq!(t.endpoint, None, "genai's own endpoint");
        assert!(matches!(t.auth, AuthData::Key(ref k) if k == "sk-ant"));

        let err = resolve(&conn, Agent::Coach).unwrap().with_key(no_key).unwrap_err().to_string();
        assert!(err.contains("Settings"), "a key missing from the Keychain points to Settings: {err}");
    }

    #[test]
    fn local_calls_go_to_the_saved_url_without_a_key() {
        let conn = db::open_in_memory().unwrap();
        set_base_url(&conn, Provider::LmStudio, "http://mac-studio:1234/v1").unwrap();
        set_base_url(&conn, Provider::Ollama, "http://localhost:11434").unwrap();
        set_model(&conn, Agent::Default, Some(&m(Provider::LmStudio, "qwen3-8b"))).unwrap();
        set_model(&conn, Agent::Tutor, Some(&m(Provider::Ollama, "gemma3"))).unwrap();

        let lm = resolve(&conn, Agent::Partner).unwrap().with_key(|_| panic!("local Providers have no key")).unwrap();
        assert_eq!(lm.kind, AdapterKind::OpenAI, "LM Studio speaks the OpenAI protocol");
        assert_eq!(lm.endpoint.as_deref(), Some("http://mac-studio:1234/v1/"));

        let ollama = resolve(&conn, Agent::Tutor).unwrap().with_key(no_key).unwrap();
        assert_eq!(ollama.kind, AdapterKind::Ollama);
        assert_eq!(ollama.endpoint.as_deref(), Some("http://localhost:11434/"));
        assert!(matches!(ollama.auth, AuthData::None));
    }

    #[test]
    fn openrouter_must_honour_a_json_schema() {
        let schema = ChatOptions::default()
            .with_response_format(ChatResponseFormat::JsonSpec(JsonSpec::new("x", serde_json::json!({"type": "object"}))));
        let body = options_for(AdapterKind::OpenRouter, schema.clone().with_temperature(0.9)).extra_body;
        assert_eq!(options_for(AdapterKind::OpenRouter, schema.clone().with_temperature(0.9)).temperature, None);
        assert_eq!(body, Some(serde_json::json!({"provider": {"require_parameters": true}})));

        assert_eq!(options_for(AdapterKind::OpenRouter, ChatOptions::default()).extra_body, None, "no schema");
        assert_eq!(options_for(AdapterKind::OpenAI, schema).extra_body, None, "not OpenRouter");
    }

    #[test]
    fn a_failed_call_returns_the_error_and_streams_nothing() {
        let conn = db::open_in_memory().unwrap();
        set_base_url(&conn, Provider::Ollama, "http://127.0.0.1:9").unwrap(); // nothing listens there
        set_model(&conn, Agent::Default, Some(&m(Provider::Ollama, "gemma3"))).unwrap();
        let t = resolve(&conn, Agent::Default).unwrap().with_key(no_key).unwrap();

        let client = Client::new().unwrap();
        let mut chunks = 0;
        let res = tauri::async_runtime::block_on(stream(&client, &t, ChatRequest::from_user("hi"), ChatOptions::default(), |_| chunks += 1));
        let err = res.unwrap_err().to_string();
        assert!(err.contains("ollama") || err.contains("Ollama"), "{err}");
        assert_eq!(chunks, 0);
        assert!(tauri::async_runtime::block_on(model_names(&client, &t)).is_err());
    }
}

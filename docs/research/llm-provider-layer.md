# LLM provider layer options (Rust)

Research for [#6](https://github.com/SalimSalmi/language-learning-harness/issues/6). Checked 2026-12-16 against crate source (GitHub HEAD), crates.io, and provider docs.

## Question

Which Rust crates cover OpenAI, Anthropic, Google, OpenRouter and OpenAI-compatible local endpoints (Ollama / LM Studio)? How do they compare on streaming, structured output (JSON schema) and tool calling? Should one crate cover all of them, or should we target the OpenAI-compatible protocol and call Anthropic natively?

## Recommendation

**Use `genai` (jeremychone/rust-genai), pinned to the 0.7.x stable line.** It is the only candidate that is just a provider-abstraction library and nothing more. It speaks each provider's native protocol: OpenAI, Anthropic Messages, Gemini `generateContent` and Ollama's native API. It has an explicit OpenRouter adapter and custom OpenAI-compatible endpoints for LM Studio. Streaming, tools and `ChatResponseFormat::JsonSpec` (JSON schema) are mapped per adapter. One interface covers every provider we need.

- **Fallback if genai churns too much:** `async-openai` with a custom `api_base` for OpenAI, OpenRouter, Gemini (compat endpoint), Ollama and LM Studio, plus a small hand-written client for Anthropic Messages (about 1 HTTP call and 1 SSE parser). This is the "OpenAI-compat + Anthropic native" option. It works, but we would own the Anthropic and streaming code.
- **Not recommended:** `rig`. It covers every provider, but it is an agent/RAG framework. Its README states "Rig is pre-1.0, so releases break APIs", so it brings far more surface than a chat-plus-tools harness needs.
- **Not recommended:** pure OpenAI-compat everywhere, including Anthropic. Anthropic's own docs call its compat layer "not considered a long-term or production-ready solution". It also ignores `strict` on tools and does not support prompt caching (details below).

## Crates

| Crate | Stable / latest (crates.io) | Scope | License |
|---|---|---|---|
| `genai` | 0.7.7 / 0.8.0-alpha.2 (updated 2026-12-11) | Multi-provider chat client, native adapters | MIT / Apache-2.0 |
| `rig-core` | 0.47.2 / 0.48.0-rc.2 (updated 2026-12-13) | LLM app framework (agents, RAG, vector stores, providers) | MIT |
| `async-openai` | 0.43.0 (updated 2026-11-01) | OpenAI API client only, configurable base URL | MIT |

Source: `https://crates.io/api/v1/crates/{genai,rig-core,async-openai}`.

### genai

- **Adapters:** `OpenAI`, `OpenAIResp` (Responses API), `Anthropic`, `Gemini`, `Ollama`, `OpenRouter`, and others (`src/adapter/adapter_kind.rs`). OpenRouter uses the `open_router::anthropic/claude-...` namespace and `OPEN_ROUTER_API_KEY`.
- **Model routing:** model names select the adapter (`gpt-*` goes to OpenAI, `claude-*` to Anthropic, `gemini-*` to Gemini). Unknown names fall back to local Ollama (README).
- **Custom endpoints:** `ServiceTargetResolver` (README, `examples/c06-target-resolver.rs`) or the `GENAI_{n}_ENDPOINT` env vars. This is how LM Studio (`http://localhost:1234/v1`) gets plugged in as an OpenAI-compatible target.
- **Structured output:** `ChatOptions::with_response_format(ChatResponseFormat::JsonSpec(..))` is mapped natively per adapter:
  - OpenAI: `json_schema` response format (`adapters/openai/schema.rs`).
  - Anthropic: sanitised schema into `output_config` (`adapters/anthropic/adapter_shared.rs`, `JsonSchemaDialect::AnthropicStructured`). Note that `JsonMode` without a schema maps to `None` for Anthropic.
  - Gemini: response schema (`adapters/gemini/adapter_impl.rs`).
  - Ollama: native `format` field, which takes `"json"` or the schema (`adapters/ollama/adapter_shared.rs`).
- **Tools and streaming:** tool calls are parsed in each adapter and its `streamer.rs` (openai, anthropic, gemini, ollama). Thinking and reasoning signatures are preserved across tool turns (README).
- **Caveat:** HEAD is already 0.8.0-alpha.3, so pin 0.7.x and expect some churn at 0.8.

### rig-core

- **Providers:** `crates/rig-core/src/providers/` includes openai, anthropic, gemini, openrouter, ollama, llamacpp, and many more.
- **Features:** streaming (`.prompt(..).stream()`), typed tools (`.tool(..)` with derived schemas), and `extract::<T>()` for typed output (README).
- **Anthropic structured output:** wired through `output_schema` to `output_config`. When a provider dialect lacks support it logs "Structured outputs are not supported by this provider; ignoring output_schema" (`providers/anthropic/completion.rs`), so it degrades silently rather than failing.
- **Fit:** a heavier framework (agents, RAG, vector stores) with an explicit API-breaking release policy. That is more than we need (YAGNI).

### async-openai

- `OpenAIConfig::with_api_base(..)` and `with_header(..)` (`async-openai/src/config.rs`) point it at any OpenAI-compatible server.
- It supports Chat Completions and Responses, SSE streaming, tools, `ResponseFormatJsonSchema`, and a `byot` feature that accepts your own request/response types for non-conforming servers (README).
- It has no Anthropic-native or Gemini-native support. It only works with those providers through their compat endpoints.

## Provider-side OpenAI-compatible endpoints

This decides whether "OpenAI-compat everywhere" is viable.

| Provider | Base URL | Streaming | Tools | JSON schema | Notes |
|---|---|---|---|---|---|
| OpenAI | `https://api.openai.com/v1` | yes | yes | yes (`strict`) | native |
| Anthropic | `https://api.anthropic.com/v1/` | yes | yes, but **`strict` ignored** | only `json_schema` + `strict: true` (`json_object` returns 400) | "not considered a long-term or production-ready solution"; no prompt caching; thinking not returned; Responses API unsupported [1] |
| Google Gemini | `https://generativelanguage.googleapis.com/v1beta/openai/` | yes | yes | yes | "still in beta"; `reasoning_effort` maps to thinking level [2] |
| OpenRouter | `https://openrouter.ai/api/v1` | yes | yes | model and endpoint dependent, so set `provider.require_parameters: true` [3] | it is an OpenAI-compat gateway by design |
| Ollama | `http://localhost:11434/v1` | yes | yes | `json_object` and `json_schema` [4] | quality depends on the model |
| LM Studio | `http://localhost:1234/v1` | yes | yes | yes, via llama.cpp grammar (GGUF) or Outlines (MLX); "not all models are capable ... below 7B" [5] | quality depends on the model |

## Implications for the harness

- Structured output is needed for the background evaluator, and schema conformance is **guaranteed only on native paths** for Anthropic. Through compat, tool `strict` is ignored. That is the main reason not to route Anthropic through the compat layer.
- Local models can be told to emit a schema but may not comply. The evaluator should validate and retry regardless of which crate we pick.
- OpenRouter needs `require_parameters: true` whenever a JSON schema is sent, or routing may pick a provider that silently ignores it.

## Sources

1. Anthropic, OpenAI SDK compatibility: https://platform.claude.com/docs/en/api/openai-sdk
2. Google, Gemini OpenAI compatibility: https://ai.google.dev/gemini-api/docs/openai
3. OpenRouter, Structured outputs: https://openrouter.ai/docs/features/structured-outputs
4. Ollama, OpenAI compatibility: https://docs.ollama.com/api/openai-compatibility
5. LM Studio, OpenAI compat and Structured output: https://lmstudio.ai/docs/developer/openai-compat, https://lmstudio.ai/docs/developer/openai-compat/structured-output
6. genai source: https://github.com/jeremychone/rust-genai (`src/adapter/adapter_kind.rs`, `src/adapter/adapters/*`)
7. rig source: https://github.com/0xPlaygrounds/rig (`crates/rig-core/src/providers/*`, README)
8. async-openai source: https://github.com/64bit/async-openai (`async-openai/src/config.rs`, README)

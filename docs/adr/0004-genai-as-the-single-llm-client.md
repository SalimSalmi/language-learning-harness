# `genai` is the single LLM client, speaking each Provider's native protocol

All LLM calls go through `genai` 0.7.x, pinned because 0.8 is in alpha. It has native adapters for OpenAI, Anthropic, Gemini and Ollama, plus OpenRouter, and it reaches LM Studio through a custom OpenAI-compatible target. It maps streaming, tools and JSON schemas per Provider.

## Considered options

- **OpenAI-compatible protocol everywhere:** rejected. Anthropic calls its compatibility layer "not … production-ready": it ignores tool `strict`, has no prompt caching and returns no thinking. Gemini's compatibility layer is beta.
- **rig-core:** rejected. It's a pre-1.0 agent/RAG framework that breaks its APIs, and heavier than we need.
- **Fallback** if `genai` falls short: async-openai for the OpenAI-compatible Providers, plus a small native Anthropic Messages client.

Whatever the client, Rust validates structured output and retries. Local models may ignore schemas. See [LLM provider layer options](https://github.com/SalimSalmi/language-learning-harness/issues/6).

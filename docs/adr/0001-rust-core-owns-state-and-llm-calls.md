# The Rust core owns all state, LLM calls and API keys

The React frontend is a thin view. The Rust core owns:
- the database;
- FSRS scheduling;
- tokenisation and the dictionary;
- every LLM call;
- API keys, which live in the macOS Keychain and never reach JS.

Calling Providers straight from the webview would be less code, but it would put keys in JS. It would also split agent logic, and the validation of Evaluator tool calls, across two languages. The frontend talks to the core only through commands, Channels for token streaming, and events for unsolicited pushes. Don't add `fetch` calls to Providers, or local state stores, on the frontend side. See [Frontend stack](https://github.com/SalimSalmi/language-learning-harness/issues/7).

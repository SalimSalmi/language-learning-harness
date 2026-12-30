-- The Providers that are set up. Keys live in the macOS Keychain, never here; local Providers keep their base URL.
CREATE TABLE providers (
  provider TEXT PRIMARY KEY CHECK (provider IN ('openai', 'anthropic', 'google', 'openrouter', 'ollama', 'lmstudio')),
  base_url TEXT
);

-- The Default model (agent 'default') and the optional per-agent overrides.
CREATE TABLE models (
  agent TEXT PRIMARY KEY CHECK (agent IN ('default', 'partner', 'coach', 'evaluator', 'tutor')),
  provider TEXT NOT NULL,
  model TEXT NOT NULL
);

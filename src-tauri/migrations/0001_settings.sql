-- App-wide settings: a single row. A NULL active_language means the Learner hasn't picked one yet.
CREATE TABLE app_settings (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  active_language TEXT CHECK (active_language IN ('zh', 'nl')),
  theme TEXT NOT NULL DEFAULT 'system' CHECK (theme IN ('system', 'light', 'dark'))
);
INSERT INTO app_settings (id) VALUES (1);

-- Per-Target-language settings. A NULL level means the language hasn't been opened yet.
CREATE TABLE language_settings (
  language TEXT PRIMARY KEY CHECK (language IN ('zh', 'nl')),
  level TEXT,
  pinyin INTEGER NOT NULL DEFAULT 1 CHECK (pinyin IN (0, 1))
);
INSERT INTO language_settings (language) VALUES ('zh'), ('nl');

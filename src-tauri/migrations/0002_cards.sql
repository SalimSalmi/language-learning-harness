-- Per-language daily targets and scheduling. starter_imported flips once the starter deck has been
-- imported, so deleting starter Items never brings them back.
ALTER TABLE language_settings ADD COLUMN daily_goal INTEGER NOT NULL DEFAULT 50 CHECK (daily_goal > 0);
ALTER TABLE language_settings ADD COLUMN new_card_limit INTEGER NOT NULL DEFAULT 10 CHECK (new_card_limit >= 0);
ALTER TABLE language_settings ADD COLUMN desired_retention REAL NOT NULL DEFAULT 0.9;
ALTER TABLE language_settings ADD COLUMN starter_imported INTEGER NOT NULL DEFAULT 0;

-- A Word, Sentence or Correction. IDs are UUIDv7 text.
CREATE TABLE item (
  id TEXT PRIMARY KEY,
  language TEXT NOT NULL CHECK (language IN ('zh', 'nl')),
  kind TEXT NOT NULL CHECK (kind IN ('word', 'sentence', 'correction')),
  origin TEXT NOT NULL CHECK (origin IN ('starter', 'dictionary', 'tutor', 'evaluator')),
  text TEXT NOT NULL,          -- Word: hanzi / lemma; Sentence and Correction: the target text
  reading TEXT,                -- Word, zh: pinyin with tone marks
  gender TEXT,                 -- Word, nl: de / het
  gloss TEXT NOT NULL,         -- Word: English gloss; Sentence and Correction: English translation
  original TEXT,               -- Correction: the Learner's attempt
  entry_id INTEGER,            -- Word: its dictionary entry in the language data file
  norm TEXT NOT NULL,          -- dedupe key: a Word's dictionary headword (kept through edits), or the normalised sentence
  note TEXT NOT NULL DEFAULT '',
  deck_rank INTEGER,           -- starter deck order; new Cards come in this order, then by id
  suspended INTEGER NOT NULL DEFAULT 0 CHECK (suspended IN (0, 1)),
  deleted_at TEXT,             -- soft-delete tombstone
  UNIQUE (language, kind, norm)
);

CREATE TABLE card (
  id TEXT PRIMARY KEY,
  item_id TEXT NOT NULL REFERENCES item (id),
  direction TEXT NOT NULL CHECK (direction IN ('recognition', 'production')),
  UNIQUE (item_id, direction)
);

-- Append-only, never updated (ADR 0002). reviewed_at is local time with its offset
-- (2026-12-28T09:15:00+01:00) so Study days stay local. Only source = review rows are scheduled.
CREATE TABLE review_log (
  id TEXT PRIMARY KEY,
  card_id TEXT NOT NULL REFERENCES card (id),
  reviewed_at TEXT NOT NULL,
  source TEXT NOT NULL CHECK (source IN ('review', 'dictionary', 'evaluator')),
  rating INTEGER CHECK (rating BETWEEN 1 AND 4),
  outcome TEXT CHECK (outcome IN ('pass', 'fail')),
  CHECK ((source = 'review') = (rating IS NOT NULL AND outcome IS NULL))
);
CREATE INDEX review_log_card ON review_log (card_id, reviewed_at);

-- Cache, rebuilt by replaying review_log. Days are Study day numbers (see cards.rs).
CREATE TABLE card_state (
  card_id TEXT PRIMARY KEY REFERENCES card (id),
  stability REAL NOT NULL,
  difficulty REAL NOT NULL,
  stability_fast REAL NOT NULL,
  last_day INTEGER NOT NULL,
  due_day INTEGER NOT NULL
);

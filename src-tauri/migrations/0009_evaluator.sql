-- A Proposal: an Item the Evaluator suggests from one Learner message. The Item exists only once
-- the Learner accepts it (ADR 0005); `norm` is the Item's dedupe key (see cards.rs).
CREATE TABLE proposal (
  id TEXT PRIMARY KEY,
  conversation_id TEXT NOT NULL REFERENCES conversation (id),
  message_id TEXT NOT NULL REFERENCES message (id),
  kind TEXT NOT NULL CHECK (kind IN ('word', 'sentence', 'correction')),
  text TEXT NOT NULL,      -- Word: its headword; Sentence and Correction: the target text
  english TEXT NOT NULL,   -- Word: its gloss; Sentence and Correction: the translation
  original TEXT,           -- Correction: the Learner's mistake, as they wrote it
  norm TEXT NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'accepted', 'dismissed')),
  item_id TEXT REFERENCES item (id),
  CHECK ((kind = 'correction') = (original IS NOT NULL))
);
CREATE INDEX proposal_conversation ON proposal (conversation_id, id);

-- One row per Learner message once the Evaluator's run ends: evaluated, or not (both tries failed).
-- It records the Provider and model, or none when no model was set up.
CREATE TABLE evaluation (
  message_id TEXT PRIMARY KEY REFERENCES message (id),
  evaluated INTEGER NOT NULL CHECK (evaluated IN (0, 1)),
  provider TEXT,
  model TEXT,
  error TEXT,
  finished_at TEXT NOT NULL
);

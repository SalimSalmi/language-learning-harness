-- A Conversation about one Scenario. It records the Level it started at and the due Words the Partner
-- was given, both fixed when it starts.
CREATE TABLE conversation (
  id TEXT PRIMARY KEY,
  language TEXT NOT NULL CHECK (language IN ('zh', 'nl')),
  topic TEXT NOT NULL,
  setting TEXT NOT NULL,
  partner_role TEXT NOT NULL,
  learner_role TEXT NOT NULL,
  goal TEXT NOT NULL DEFAULT '',
  level TEXT NOT NULL,
  due_words TEXT NOT NULL,   -- JSON array of the Words' text
  started_at TEXT NOT NULL   -- local time with its offset, like review_log.reviewed_at
);

-- Partner, Learner and Feedback messages, in id (UUIDv7) order. Partner and Feedback messages record
-- the Provider and model that wrote them; Feedback keeps the Coach's corrected text and explanation.
CREATE TABLE message (
  id TEXT PRIMARY KEY,
  conversation_id TEXT NOT NULL REFERENCES conversation (id),
  role TEXT NOT NULL CHECK (role IN ('partner', 'learner', 'feedback')),
  text TEXT NOT NULL,
  explanation TEXT,
  provider TEXT,
  model TEXT,
  sent_at TEXT NOT NULL,
  CHECK ((role = 'learner') = (provider IS NULL AND model IS NULL)),
  CHECK ((role = 'feedback') = (explanation IS NOT NULL))
);
CREATE INDEX message_conversation ON message (conversation_id, id);

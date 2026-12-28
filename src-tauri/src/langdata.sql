-- Schema of a language data file (zh.sqlite / nl.sqlite), CC BY-SA 4.0. Built offline by
-- scripts/build_langdata.py and opened read-only by the app (src/langdata.rs).

CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);

-- One dictionary entry. A headword may have several (readings, parts of speech).
CREATE TABLE entry (
  id INTEGER PRIMARY KEY,
  headword TEXT NOT NULL,       -- zh: simplified; nl: lemma
  reading TEXT,                 -- zh: pinyin with tone marks; nl: IPA
  pos TEXT,                     -- nl only
  gender TEXT,                  -- nl nouns: 'de', 'het' or 'de/het'
  glosses TEXT NOT NULL,        -- JSON array of English glosses
  extra TEXT NOT NULL,          -- JSON array of [label, value], e.g. ["plural", "huizen"]
  freq INTEGER NOT NULL,        -- wordfreq frequency of the headword, scaled to a count (>= 1)
  provenance TEXT NOT NULL CHECK (provenance IN ('cedict', 'wiktionary'))
);
CREATE INDEX entry_headword ON entry (headword);

-- nl: lowercased surface form -> lemma, from Wiktionary forms and form_of. Every lemma maps to itself.
CREATE TABLE form (form TEXT NOT NULL, lemma TEXT NOT NULL, PRIMARY KEY (form, lemma)) WITHOUT ROWID;

-- nl: split separable verbs: (finite verb form, particle) -> lemma, e.g. ('belde', 'op') -> 'opbellen'.
CREATE TABLE separable (
  verb TEXT NOT NULL, particle TEXT NOT NULL, lemma TEXT NOT NULL,
  PRIMARY KEY (verb, particle, lemma)
) WITHOUT ROWID;

-- The starter deck, in deck order.
CREATE TABLE deck (rank INTEGER PRIMARY KEY, entry_id INTEGER NOT NULL REFERENCES entry (id));

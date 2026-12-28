-- Today-only shortcuts from the "All done" screen; day is a Study day number (see cards.rs).
-- Extra new Cards on top of the New card limit.
CREATE TABLE extra_new (
  language TEXT NOT NULL CHECK (language IN ('zh', 'nl')),
  day INTEGER NOT NULL,
  cards INTEGER NOT NULL CHECK (cards > 0),
  PRIMARY KEY (language, day)
);
-- Cards brought forward to be reviewed ahead of schedule on that day.
CREATE TABLE review_ahead (
  card_id TEXT NOT NULL REFERENCES card (id),
  day INTEGER NOT NULL,
  PRIMARY KEY (card_id, day)
);

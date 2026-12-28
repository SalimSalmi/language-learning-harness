-- Study days on which a rating emptied the day's queue ("All done"): those days meet the Daily goal
-- even below it, as the New card limit can leave too few Cards to reach it.
CREATE TABLE queue_cleared (
  language TEXT NOT NULL CHECK (language IN ('zh', 'nl')),
  day INTEGER NOT NULL,
  PRIMARY KEY (language, day)
);

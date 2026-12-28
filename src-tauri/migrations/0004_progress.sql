-- Each language's Daily goal from the Study day it was set (see cards.rs), so changing it never
-- re-marks earlier days. language_settings.daily_goal stays the current goal. Until now no history
-- was kept, so the current goal counts from the start.
CREATE TABLE daily_goal_log (
  language TEXT NOT NULL CHECK (language IN ('zh', 'nl')),
  day INTEGER NOT NULL,
  daily_goal INTEGER NOT NULL CHECK (daily_goal > 0),
  PRIMARY KEY (language, day)
);
INSERT INTO daily_goal_log (language, day, daily_goal) SELECT language, 0, daily_goal FROM language_settings;

-- Study days on which a rating emptied the day's queue ("All done"): those days meet the Daily goal
-- even below it, as the New card limit can leave too few Cards to reach it.
CREATE TABLE queue_cleared (
  language TEXT NOT NULL CHECK (language IN ('zh', 'nl')),
  day INTEGER NOT NULL,
  PRIMARY KEY (language, day)
);

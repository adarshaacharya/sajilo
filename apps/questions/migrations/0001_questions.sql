-- Questions to the assistant that people's Sajilo sent to teach its model.
--
-- `sender` is a random id used for nothing else, so a person can have what they
-- sent deleted, and so one person's questions aren't split between training and
-- testing. It can't be joined to the usage counts, which have an id of their own
-- in another database. The day and the time aren't stored, only the week, and
-- WITHOUT ROWID so the order rows arrived in isn't kept either.
CREATE TABLE questions (
  sender TEXT NOT NULL,
  batch TEXT NOT NULL, -- random, so a batch sent twice is stored once
  position INTEGER NOT NULL, -- in the batch as it was sent
  week TEXT NOT NULL, -- the Monday it began, 2026-12-28
  question TEXT NOT NULL,
  actions TEXT NOT NULL, -- what it was taken for, with commas; '' for nothing
  ending TEXT NOT NULL, -- used, saved, cancelled, again or none
  spoken INTEGER NOT NULL, -- 1 when it was heard, so it may be misheard
  version TEXT NOT NULL,
  model TEXT NOT NULL,
  language TEXT NOT NULL,
  PRIMARY KEY (sender, batch, position)
) WITHOUT ROWID;

CREATE INDEX questions_week ON questions (week);

-- The voice that asked a question, Opus in Ogg. Here and not in a file store,
-- which would keep the minute each file arrived, and could be left behind when
-- the question is deleted. Kept one year, the question two.
CREATE TABLE clips (
  sender TEXT NOT NULL,
  batch TEXT NOT NULL,
  position INTEGER NOT NULL,
  week TEXT NOT NULL,
  sound BLOB NOT NULL,
  PRIMARY KEY (sender, batch, position)
) WITHOUT ROWID;

CREATE INDEX clips_week ON clips (week);

-- How much came in a week, to stop a flood without counting rows each time.
-- `held` is how many the app let through and the second check did not: when it
-- grows, the app's own check is missing something.
CREATE TABLE weeks (
  week TEXT PRIMARY KEY,
  stored INTEGER NOT NULL,
  held INTEGER NOT NULL,
  clip_bytes INTEGER NOT NULL DEFAULT 0
) WITHOUT ROWID;

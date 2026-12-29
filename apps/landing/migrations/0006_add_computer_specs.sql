-- What computers people have, so an optional download can be made the right
-- size. From 0.1.52.
--
-- Counted, not logged, and never linked to an install: the app sends this as
-- its own message without the id the daily count carries, once per app version.
-- One row per month and distinct set of specs, holding how many computers
-- reported it. There is no id, no day, no time and no country.
--
-- WITHOUT ROWID is part of that promise. An ordinary table numbers its rows in
-- the order they arrive, which could be lined up against `app_usage.seen_at`
-- to guess whose computer a row is. This one keeps rows in key order only.
--
-- A value the app could not read, or the endpoint refused, is '' (or 0).
-- A computer is counted once per version, so compare within one version
-- rather than adding versions together.
CREATE TABLE IF NOT EXISTS computer_specs (
  month TEXT NOT NULL, -- 2026-12
  version TEXT NOT NULL,
  system TEXT NOT NULL, -- Windows 11 24H2
  model TEXT NOT NULL, -- Dell Inspiron 15 3511
  processor TEXT NOT NULL,
  cores INTEGER NOT NULL, -- physical cores
  graphics TEXT NOT NULL, -- more than one is joined with " + "
  ram_gb INTEGER NOT NULL,
  free_disk TEXT NOT NULL, -- under-5, 5-20, 20-50, over-50 (GB)
  computers INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (month, version, system, model, processor, cores, graphics, ram_gb, free_disk)
) WITHOUT ROWID;

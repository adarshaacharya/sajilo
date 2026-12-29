-- What broke in the app, so it can be fixed without asking for a terminal's
-- output. From 0.1.52.
--
-- Counted like `computer_specs`: no install id, no time, no country, and
-- WITHOUT ROWID so the order rows arrived in isn't kept either. One row per
-- UTC day and distinct error, holding how many times it was reported; an app
-- reports the same error once a day. `trace` is from the first of them.
--
-- The app takes out anything personal before sending, and the endpoint refuses
-- what still looks it. Rows are deleted 90 days on; see `countError`.
CREATE TABLE IF NOT EXISTS app_errors (
  day TEXT NOT NULL, -- 2026-12-29
  version TEXT NOT NULL,
  system TEXT NOT NULL, -- Ubuntu 24.04
  package TEXT NOT NULL, -- appimage, package (.deb, .rpm) or app
  place TEXT NOT NULL, -- screen, script, link, update, crash
  message TEXT NOT NULL,
  trace TEXT NOT NULL,
  reports INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (day, version, system, package, place, message)
) WITHOUT ROWID;

/**
 * What the telemetry endpoint keeps of an error an app hit.
 *
 * The app takes out anything personal before sending; see
 * `commands::error_report`. This is the second look: a report that still holds
 * something shaped like a person's folder or address, or that isn't plain
 * text, is refused whole.
 */

export type ErrorReport = {
  version: string;
  system: string;
  package: string;
  place: string;
  message: string;
  trace: string;
};

/** How long a report is kept, in days. */
export const KEEP_DAYS = 90;
/**
 * Different errors stored a day, so a flood can't fill the database. The
 * download and usage counts live in it too: at the largest a report can be,
 * this many for KEEP_DAYS is about 100 MB of D1's 500.
 */
export const MAX_PER_DAY = 300;

const MAX_SYSTEM = 64;
const MAX_MESSAGE = 500;
const MAX_TRACE = 3_000;
const VERSION_PATTERN = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]{1,16})?$/;
const PLACES = ["screen", "script", "link", "update", "crash", "freeze", "source"];
const PACKAGES = ["app", "appimage", "package"];
const PLAIN = /^[\n\x20-\x7e]*$/;
const PERSONAL = /\/(?:Users|home)\/\w|[A-Za-z]:\\Users\\\w|[\w.+-]+@[\w-]+\.[a-z]{2,}/;

function text(value: unknown, limit: number): string | null {
  return typeof value === "string" && value.length <= limit && PLAIN.test(value) && !PERSONAL.test(value)
    ? value
    : null;
}

/** The report, or `null` when any part of it isn't what an app sends. */
export function errorReport(payload: Record<string, unknown>): ErrorReport | null {
  const version = text(payload.version, 32);
  const system = text(payload.system, MAX_SYSTEM);
  const message = text(payload.message, MAX_MESSAGE);
  const trace = text(payload.trace, MAX_TRACE);
  const place = PLACES.find((known) => known === payload.place);
  const kind = PACKAGES.find((known) => known === payload.package);
  if (!version || !VERSION_PATTERN.test(version)) return null;
  if (system === null || !message || trace === null || !place || !kind) return null;
  // A source breaks for everyone at once, whatever they run. Without the
  // system that is one row a day instead of one for every system there is.
  return { version, system: place === "source" ? "" : system, package: kind, place, message, trace };
}

import { computerSpecs, utcMonth } from "./computer";
import { errorReport, KEEP_DAYS, MAX_PER_DAY } from "./errors";
import { usageEvents, usageSettings } from "./usage";

type Environment = {
  DB: D1Database;
};

type Ping = {
  /**
   * The install's own random v4 uuid, sent from 0.1.28. Optional forever:
   * every build before that sends none and still has to be counted, and an
   * install whose owner switched the count off never had one to send.
   */
  installId?: string;
  version: string;
  platform: (typeof PLATFORMS)[number];
  architecture: (typeof ARCHITECTURES)[number];
  /** The UTC date the app de-duplicated against. Sent from 0.1.25. */
  dayUtc?: string;
  /**
   * The Nepal date builds up to 0.1.24 de-duplicate against. Still accepted so
   * those installs keep counting, but a Nepal day does not line up with a UTC
   * one, so it is never used to file the count.
   */
  dayNpt?: string;
  gapDays: number;
  upgradedFromVersion?: string;
  /**
   * Uses of each feature since the install's last report, sent from 0.1.29:
   * screen, tab and action names from the app's fixed list, never content.
   */
  events?: unknown;
  /** A few display choices, each a short word, sent from 0.1.29. */
  settings?: unknown;
};

const DAY_MILLISECONDS = 24 * 60 * 60 * 1_000;
// Room for every feature on the app's list being used in a day, or for an
// error and where it came from; still far too small to carry a document.
const MAX_BODY_BYTES = 8_192;

const MAX_GAP_DAYS = 45;
const MAX_VERSION = 32;
const VERSION_PATTERN = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/;
const DAY_PATTERN = /^\d{4}-\d{2}-\d{2}$/;
// v4 specifically: the version nibble and variant bits are pinned, so a v1
// uuid — which would carry the sender's MAC address and a timestamp — is
// rejected rather than stored, whatever the app happens to send.
const INSTALL_ID_PATTERN = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
// "other" is a real answer, not a malformed one: a build for a target nobody
// planned for should still be counted rather than retry a rejection forever.
const PLATFORMS = ["macos", "windows", "linux", "other"] as const;
const ARCHITECTURES = ["arm64", "x64", "other"] as const;

const PATHS = ["/v1/ping", "/v1/computer", "/v1/error"];

function utcDay(now = Date.now()): string {
  return new Date(now).toISOString().slice(0, 10);
}

/**
 * The UTC day a ping counts towards, as the instant that day began.
 *
 * The app de-duplicates by its own UTC day, so that is the day to file it
 * under — filed by arrival instead, a ping sent at 23:59 lands on tomorrow and
 * tomorrow's ping counts the same install twice. A device clock more than a day
 * out is not trusted, and an older build's Nepal day cannot be mapped onto a UTC
 * one; both fall back to the day the ping arrived.
 */
function dayStartedAtUtc(ping: Ping, now = Date.now()): string {
  const plausible = [now - DAY_MILLISECONDS, now, now + DAY_MILLISECONDS].map(utcDay);
  const day = ping.dayUtc !== undefined && plausible.includes(ping.dayUtc) ? ping.dayUtc : utcDay(now);
  return `${day}T00:00:00Z`;
}

function isDay(value: unknown): boolean {
  return typeof value === "string" && DAY_PATTERN.test(value);
}

function isPing(value: unknown): value is Ping {
  if (typeof value !== "object" || value === null || Array.isArray(value)) return false;
  const ping = value as Record<string, unknown>;
  return (
    (ping.installId === undefined ||
      (typeof ping.installId === "string" && INSTALL_ID_PATTERN.test(ping.installId))) &&
    typeof ping.version === "string" &&
    VERSION_PATTERN.test(ping.version) &&
    PLATFORMS.some((platform) => platform === ping.platform) &&
    ARCHITECTURES.some((architecture) => architecture === ping.architecture) &&
    (ping.dayUtc !== undefined || ping.dayNpt !== undefined) &&
    (ping.dayUtc === undefined || isDay(ping.dayUtc)) &&
    (ping.dayNpt === undefined || isDay(ping.dayNpt)) &&
    Number.isInteger(ping.gapDays) &&
    Number(ping.gapDays) >= 0 &&
    Number(ping.gapDays) <= MAX_GAP_DAYS &&
    (ping.upgradedFromVersion === undefined ||
      (typeof ping.upgradedFromVersion === "string" && VERSION_PATTERN.test(ping.upgradedFromVersion)))
  );
}

function empty(status: number, headers?: HeadersInit): Response {
  return new Response(null, { status, headers });
}

/** The request's JSON object, or the response that refuses it. */
async function readPayload(request: Request): Promise<Record<string, unknown> | Response> {
  if (Number(request.headers.get("content-length") ?? "0") > MAX_BODY_BYTES) return empty(413);

  // A chunked body carries no content-length, so the header check alone is
  // not a limit. The body is measured after reading as well.
  const body = await request.text();
  if (body.length > MAX_BODY_BYTES) return empty(413);

  let payload: unknown;
  try {
    payload = JSON.parse(body);
  } catch {
    return empty(400);
  }
  if (typeof payload !== "object" || payload === null || Array.isArray(payload)) return empty(422);
  return payload as Record<string, unknown>;
}

/**
 * Adds one computer's specs to the month's count.
 *
 * Deliberately knows nothing else: the app sends no install id here, and the
 * day, the time, the country and the address the request came from are neither
 * stored nor logged. See migration 0006 for why the table keeps no order either.
 */
async function countComputer(payload: Record<string, unknown>, env: Environment): Promise<Response> {
  const { version } = payload;
  if (typeof version !== "string" || version.length > MAX_VERSION || !VERSION_PATTERN.test(version)) {
    return empty(422);
  }
  const specs = computerSpecs(payload);
  if (specs !== null) {
    await env.DB.prepare(
      `INSERT INTO computer_specs
        (month, version, system, model, processor, cores, graphics, ram_gb, free_disk, computers)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, 1)
       ON CONFLICT(month, version, system, model, processor, cores, graphics, ram_gb, free_disk)
       DO UPDATE SET computers = computers + 1`,
    )
      .bind(
        utcMonth(),
        version,
        specs.system,
        specs.model,
        specs.processor,
        specs.cores,
        specs.graphics,
        specs.ramGb,
        specs.freeDisk,
      )
      .run();
  }
  return empty(204, { "cache-control": "no-store" });
}

/**
 * Adds one error to the day's count, and forgets those past keeping.
 *
 * Like the specs, it carries no install id, and neither the country nor the
 * address the request came from is stored or logged.
 */
async function countError(payload: Record<string, unknown>, env: Environment): Promise<Response> {
  const report = errorReport(payload);
  if (report === null) return empty(422);
  const today = utcDay();
  await env.DB.batch([
    env.DB.prepare("DELETE FROM app_errors WHERE day < ?").bind(utcDay(Date.now() - KEEP_DAYS * DAY_MILLISECONDS)),
    env.DB.prepare(
      `INSERT INTO app_errors (day, version, system, package, place, message, trace, reports)
       SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, 1
       WHERE (SELECT COUNT(*) FROM app_errors WHERE day = ?1) < ?8
       ON CONFLICT(day, version, system, package, place, message) DO UPDATE SET reports = reports + 1`,
    ).bind(
      today,
      report.version,
      report.system,
      report.package,
      report.place,
      report.message,
      report.trace,
      MAX_PER_DAY,
    ),
  ]);
  return empty(204, { "cache-control": "no-store" });
}

export default {
  async fetch(request, env): Promise<Response> {
    const url = new URL(request.url);
    if (!PATHS.includes(url.pathname)) return empty(404);
    if (request.method !== "POST") return empty(405, { allow: "POST" });

    const payload = await readPayload(request);
    if (payload instanceof Response) return payload;
    if (url.pathname === "/v1/computer") return countComputer(payload, env);
    if (url.pathname === "/v1/error") return countError(payload, env);
    if (!isPing(payload)) return empty(422);

    const country = request.cf?.country ?? "XX";
    const upgradedFromVersion = payload.upgradedFromVersion ?? "";
    // When this ping arrived, to the second.
    //
    // Taken here rather than from the payload because the app sends a day and
    // no clock time. It is the app's background refresh that reaches the
    // endpoint — 15 seconds after launch and hourly after that — so this marks
    // when the app was running, not when anyone opened a screen. Precise enough
    // to order two pings; not a record of when Sajilo was used.
    const seenAt = new Date().toISOString();

    // One table or the other, never both, so no install is counted twice.
    //
    // A ping carrying an id (0.1.28 and later) goes to `app_usage`, which keys
    // on that id and is the table everything moves to. A ping without one
    // (0.1.27 and earlier) can only be counted in aggregate, so it keeps
    // writing `app_pings` exactly as it always has. As installs update, traffic
    // moves from the second to the first on its own; once little enough is
    // left, `app_pings` can be dropped and `app_usage` is the whole picture.
    const write =
      payload.installId !== undefined
        ? // A row is inserted and never updated: it records what was true that
          // day. Re-pinging a day already recorded collides on the primary key
          // and is dropped, so a retry or a clock nudged backwards cannot count
          // a day twice.
          env.DB.prepare(
            `INSERT INTO app_usage
              (install_id, day, seen_at, version, platform, architecture, country)
             VALUES (?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(install_id, day) DO NOTHING`,
          ).bind(
            payload.installId,
            dayStartedAtUtc(payload),
            seenAt,
            payload.version,
            payload.platform,
            payload.architecture,
            country,
          )
        : env.DB.prepare(
            `INSERT INTO app_pings
        (day_started_at_utc, version, platform, architecture, country, gap_days, upgraded_from_version, pings)
       VALUES (?, ?, ?, ?, ?, ?, ?, 1)
       ON CONFLICT(day_started_at_utc, version, platform, architecture, country, gap_days, upgraded_from_version)
       DO UPDATE SET pings = pings + 1`,
          ).bind(
            dayStartedAtUtc(payload),
            payload.version,
            payload.platform,
            payload.architecture,
            country,
            payload.gapDays,
            upgradedFromVersion,
          );

    // Feature counts and choices, only from builds that send an id (every
    // build that sends them does). Same rule as `app_usage`: a day already
    // recorded for an install is kept, so a retry cannot count it twice.
    const extra: D1PreparedStatement[] = [];
    if (payload.installId !== undefined) {
      const day = dayStartedAtUtc(payload);
      for (const [event, count] of usageEvents(payload.events)) {
        extra.push(
          env.DB.prepare(
            `INSERT INTO usage_events (install_id, day, event, count)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(install_id, day, event) DO NOTHING`,
          ).bind(payload.installId, day, event, count),
        );
      }
      for (const [key, value] of usageSettings(payload.settings)) {
        extra.push(
          env.DB.prepare(
            `INSERT INTO usage_settings (install_id, day, key, value)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(install_id, day, key) DO NOTHING`,
          ).bind(payload.installId, day, key, value),
        );
      }
    }

    await env.DB.batch([write, ...extra]);

    return empty(204, { "cache-control": "no-store" });
  },
} satisfies ExportedHandler<Environment>;

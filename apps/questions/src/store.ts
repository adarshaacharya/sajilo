import { type Batch, isRandomId, readBatch } from "./batch";
import { isClip, MAX_CLIP_BYTES } from "./clip";
import { isPrivate } from "./private";

export type Environment = {
  DB: D1Database;
};

const PATHS = ["/v1/questions", "/v1/clip", "/v1/forget"];
const DAY_MILLISECONDS = 24 * 60 * 60 * 1_000;
/** Two years, and one for a voice. */
export const KEEP_DAYS = 730;
export const KEEP_CLIP_DAYS = 365;
/** Fifty questions of the longest kind in Nepali letters, and then some. */
const MAX_BODY_BYTES = 65_536;
/** Most stored of one sender, and of everyone, in a week. */
export const MAX_SENDER_WEEK = 200;
export const MAX_WEEK = 20_000;
/** About 500 clips of five seconds. A year of full weeks fits the free 500 MB. */
export const MAX_CLIP_BYTES_WEEK = 8_000_000;

/** The Monday, in UTC, of the week `now` is in. */
export function weekOf(now: number): string {
  const daysSinceMonday = (new Date(now).getUTCDay() + 6) % 7;
  return new Date(now - daysSinceMonday * DAY_MILLISECONDS).toISOString().slice(0, 10);
}

function empty(status: number, headers?: HeadersInit): Response {
  return new Response(null, { status, headers: { "cache-control": "no-store", ...headers } });
}

/** The app keeps what it has and tries again another day. */
function tryTomorrow(): Response {
  return empty(429, { "retry-after": String(DAY_MILLISECONDS / 1_000) });
}

/** The request's body, or the response that refuses it. */
async function readBody(request: Request, most: number): Promise<ArrayBuffer | Response> {
  if (Number(request.headers.get("content-length") ?? "0") > most) return empty(413);
  // A chunked body has no content-length, so it is measured as well.
  const body = await request.arrayBuffer();
  return body.byteLength > most ? empty(413) : body;
}

/** The request's JSON, or the response that refuses it. */
async function readPayload(request: Request): Promise<{ value: unknown } | Response> {
  const body = await readBody(request, MAX_BODY_BYTES);
  if (body instanceof Response) return body;
  try {
    return { value: JSON.parse(new TextDecoder().decode(body)) };
  } catch {
    return empty(400);
  }
}

/**
 * Stores what passes the second look. The rest is only counted, and the sender
 * isn't told: there is nothing for it to do about it.
 */
async function store(batch: Batch, env: Environment, now: number): Promise<Response> {
  const week = weekOf(now);
  const before = await env.DB.prepare(
    `SELECT
       EXISTS (SELECT 1 FROM questions WHERE sender = ?1 AND batch = ?2) AS known,
       (SELECT COUNT(*) FROM questions WHERE sender = ?1 AND week = ?3) AS theirs,
       COALESCE((SELECT stored FROM weeks WHERE week = ?3), 0) AS everyones`,
  )
    .bind(batch.sender, batch.batch, week)
    .first<{ known: number; theirs: number; everyones: number }>();
  if (before === null) return empty(503);
  if (before.known) return empty(204);

  const open = batch.questions
    .map((asked, position) => ({ ...asked, position }))
    .filter(({ question, actions }) => !isPrivate(question, actions));
  if (before.theirs + open.length > MAX_SENDER_WEEK || before.everyones + open.length > MAX_WEEK) {
    return tryTomorrow();
  }

  await env.DB.batch([
    env.DB.prepare(
      `INSERT INTO weeks (week, stored, held) VALUES (?1, ?2, ?3)
       ON CONFLICT(week) DO UPDATE SET stored = stored + ?2, held = held + ?3`,
    ).bind(week, open.length, batch.questions.length - open.length),
    ...open.map(({ question, actions, ending, spoken, position }) =>
      env.DB.prepare(
        `INSERT INTO questions
          (sender, batch, position, week, question, actions, ending, spoken, version, model, language)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT DO NOTHING`,
      ).bind(
        batch.sender,
        batch.batch,
        position,
        week,
        question.trim(),
        actions.join(","),
        ending,
        spoken ? 1 : 0,
        batch.version,
        batch.model,
        batch.language,
      ),
    ),
  ]);
  return empty(204);
}

/**
 * Stores the voice behind a question that is already here, named in `x-clip` as
 * `sender/batch/position`. A header, since addresses end up in more places.
 *
 * Only for a question that was heard, was understood and has no gap: a word left
 * out of the text would still be heard in the clip.
 */
async function storeClip(request: Request, env: Environment, now: number): Promise<Response> {
  const [sender, batch, position = "", ...rest] = (request.headers.get("x-clip") ?? "").split("/");
  if (!isRandomId(sender) || !isRandomId(batch) || !/^\d{1,2}$/.test(position) || rest.length > 0) return empty(422);
  const body = await readBody(request, MAX_CLIP_BYTES);
  if (body instanceof Response) return body;
  if (!isClip(new Uint8Array(body))) return empty(422);

  const week = weekOf(now);
  const before = await env.DB.prepare(
    `SELECT
       EXISTS (SELECT 1 FROM questions WHERE sender = ?1 AND batch = ?2 AND position = ?3
                 AND spoken = 1 AND actions <> '' AND instr(question, '[?]') = 0) AS asked,
       EXISTS (SELECT 1 FROM clips WHERE sender = ?1 AND batch = ?2 AND position = ?3) AS known,
       COALESCE((SELECT clip_bytes FROM weeks WHERE week = ?4), 0) AS everyones`,
  )
    .bind(sender, batch, Number(position), week)
    .first<{ asked: number; known: number; everyones: number }>();
  if (before === null) return empty(503);
  if (!before.asked) return empty(404);
  if (before.known) return empty(204);
  if (before.everyones + body.byteLength > MAX_CLIP_BYTES_WEEK) return tryTomorrow();

  await env.DB.batch([
    env.DB.prepare(
      `INSERT INTO weeks (week, stored, held, clip_bytes) VALUES (?1, 0, 0, ?2)
       ON CONFLICT(week) DO UPDATE SET clip_bytes = clip_bytes + ?2`,
    ).bind(week, body.byteLength),
    env.DB.prepare(
      `INSERT INTO clips (sender, batch, position, week, sound) VALUES (?, ?, ?, ?, ?)
       ON CONFLICT DO NOTHING`,
    ).bind(sender, batch, Number(position), week, body),
  ]);
  return empty(204);
}

/** Deletes all a sender ever sent. Says the same whether there was any. */
async function forget(value: unknown, env: Environment): Promise<Response> {
  const sender = (value as { sender?: unknown } | null)?.sender;
  if (!isRandomId(sender)) return empty(422);
  await env.DB.batch([
    env.DB.prepare("DELETE FROM clips WHERE sender = ?").bind(sender),
    env.DB.prepare("DELETE FROM questions WHERE sender = ?").bind(sender),
  ]);
  return empty(204);
}

export async function answer(request: Request, env: Environment, now = Date.now()): Promise<Response> {
  const { pathname } = new URL(request.url);
  if (!PATHS.includes(pathname)) return empty(404);
  if (request.method !== "POST") return empty(405, { allow: "POST" });
  if (pathname === "/v1/clip") return storeClip(request, env, now);
  const payload = await readPayload(request);
  if (payload instanceof Response) return payload;
  if (pathname === "/v1/forget") return forget(payload.value, env);
  const batch = readBatch(payload.value);
  return batch === null ? empty(422) : store(batch, env, now);
}

/** Deletes a week as soon as a day of it is past keeping. */
export async function tidy(env: Environment, now = Date.now()): Promise<void> {
  const past = (days: number) => weekOf(now - days * DAY_MILLISECONDS);
  await env.DB.batch([
    env.DB.prepare("DELETE FROM clips WHERE week <= ?").bind(past(KEEP_CLIP_DAYS)),
    env.DB.prepare("DELETE FROM questions WHERE week <= ?").bind(past(KEEP_DAYS)),
  ]);
}

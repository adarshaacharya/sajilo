import { type Batch, isRandomId, readBatch } from "./batch";
import { isPrivate } from "./private";

export type Environment = {
  DB: D1Database;
};

const DAY_MILLISECONDS = 24 * 60 * 60 * 1_000;
/** Two years. */
export const KEEP_DAYS = 730;
/** Fifty questions of the longest kind in Nepali letters, and then some. */
const MAX_BODY_BYTES = 65_536;
/** Most stored of one sender, and of everyone, in a week. */
export const MAX_SENDER_WEEK = 200;
export const MAX_WEEK = 20_000;

/** The Monday, in UTC, of the week `now` is in. */
export function weekOf(now: number): string {
  const daysSinceMonday = (new Date(now).getUTCDay() + 6) % 7;
  return new Date(now - daysSinceMonday * DAY_MILLISECONDS).toISOString().slice(0, 10);
}

function empty(status: number, headers?: HeadersInit): Response {
  return new Response(null, { status, headers: { "cache-control": "no-store", ...headers } });
}

/** The request's JSON, or the response that refuses it. */
async function readPayload(request: Request): Promise<{ value: unknown } | Response> {
  if (Number(request.headers.get("content-length") ?? "0") > MAX_BODY_BYTES) return empty(413);
  // A chunked body has no content-length, so it is measured as well.
  const body = await request.arrayBuffer();
  if (body.byteLength > MAX_BODY_BYTES) return empty(413);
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

  const open = batch.questions.filter(({ question, actions }) => !isPrivate(question, actions));
  // The app keeps the batch and tries again another day.
  if (before.theirs + open.length > MAX_SENDER_WEEK || before.everyones + open.length > MAX_WEEK) {
    return empty(429, { "retry-after": String(DAY_MILLISECONDS / 1_000) });
  }

  await env.DB.batch([
    env.DB.prepare(
      `INSERT INTO weeks (week, stored, held) VALUES (?1, ?2, ?3)
       ON CONFLICT(week) DO UPDATE SET stored = stored + ?2, held = held + ?3`,
    ).bind(week, open.length, batch.questions.length - open.length),
    ...open.map(({ question, actions, ending, spoken }, position) =>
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

/** Deletes all a sender ever sent. Says the same whether there was any. */
async function forget(value: unknown, env: Environment): Promise<Response> {
  const sender = (value as { sender?: unknown } | null)?.sender;
  if (!isRandomId(sender)) return empty(422);
  await env.DB.prepare("DELETE FROM questions WHERE sender = ?").bind(sender).run();
  return empty(204);
}

export async function answer(request: Request, env: Environment, now = Date.now()): Promise<Response> {
  const { pathname } = new URL(request.url);
  if (pathname !== "/v1/questions" && pathname !== "/v1/forget") return empty(404);
  if (request.method !== "POST") return empty(405, { allow: "POST" });
  const payload = await readPayload(request);
  if (payload instanceof Response) return payload;
  if (pathname === "/v1/forget") return forget(payload.value, env);
  const batch = readBatch(payload.value);
  return batch === null ? empty(422) : store(batch, env, now);
}

/** Deletes a week as soon as a day of it is past keeping. */
export async function tidy(env: Environment, now = Date.now()): Promise<void> {
  const past = weekOf(now - KEEP_DAYS * DAY_MILLISECONDS);
  await env.DB.prepare("DELETE FROM questions WHERE week <= ?").bind(past).run();
}

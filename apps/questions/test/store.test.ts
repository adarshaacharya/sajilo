import { afterAll, beforeAll, beforeEach, describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { getPlatformProxy } from "wrangler";
import { clipSeconds } from "../src/clip";
import { answer, type Environment, KEEP_CLIP_DAYS, KEEP_DAYS, MAX_CLIP_BYTES_WEEK, MAX_SENDER_WEEK, MAX_WEEK, tidy, weekOf } from "../src/store";

// A real D1 on this computer, in memory: nothing here reaches Cloudflare.
let platform: Awaited<ReturnType<typeof getPlatformProxy<Environment>>>;
let env: Environment;
const NOW = Date.UTC(2026, 11, 30, 14);
const DAY = 24 * 60 * 60 * 1_000;

beforeAll(async () => {
  platform = await getPlatformProxy<Environment>({ persist: false });
  env = platform.env;
  const schema = readFileSync(new URL("../migrations/0001_questions.sql", import.meta.url), "utf8");
  const statements = schema.replace(/--.*$/gm, "").split(";");
  for (const statement of statements) {
    if (statement.trim() !== "") await env.DB.prepare(statement).run();
  }
});
beforeEach(() => env.DB.batch(["questions", "clips", "weeks"].map((table) => env.DB.prepare(`DELETE FROM ${table}`))));
afterAll(() => platform.dispose());

// Two and sixteen seconds of a hum, not a voice.
const CLIP = new Uint8Array(readFileSync(new URL("hum.ogg", import.meta.url)));
const LONG_CLIP = new Uint8Array(readFileSync(new URL("long-hum.ogg", import.meta.url)));
const weather = { question: "aaja ko mausam", actions: ["get_weather"], ending: "used", spoken: false };

function batch(changes: Record<string, unknown> = {}) {
  return {
    sender: crypto.randomUUID(),
    batch: crypto.randomUUID(),
    version: "0.1.60",
    model: "ask-1.0",
    language: "ne",
    questions: [weather],
    ...changes,
  };
}

async function post(path: string, body: unknown, now = NOW): Promise<number> {
  const text = typeof body === "string" ? body : JSON.stringify(body);
  const response = await answer(new Request(`https://example.com${path}`, { method: "POST", body: text }), env, now);
  expect(await response.text()).toBe("");
  return response.status;
}

async function stored(): Promise<Record<string, unknown>[]> {
  return (await env.DB.prepare("SELECT * FROM questions ORDER BY sender, batch, position").all()).results;
}

describe("a batch", () => {
  test("is stored with the week and nothing else about when or where", async () => {
    const sent = batch();
    expect(await post("/v1/questions", sent)).toBe(204);
    expect(await stored()).toEqual([
      {
        sender: sent.sender,
        batch: sent.batch,
        position: 0,
        week: "2026-12-28",
        question: "aaja ko mausam",
        actions: "get_weather",
        ending: "used",
        spoken: 0,
        version: "0.1.60",
        model: "ask-1.0",
        language: "ne",
      },
    ]);
  });

  test("is stored once when it is sent again, also in the next week", async () => {
    const sent = batch();
    await post("/v1/questions", sent);
    expect(await post("/v1/questions", sent)).toBe(204);
    expect(await post("/v1/questions", sent, NOW + 7 * DAY)).toBe(204);
    expect((await stored()).length).toBe(1);
  });

  test("loses its private questions, which are only counted", async () => {
    const questions = [
      { ...weather, question: "sita ko rashifal" },
      weather,
      { ...weather, actions: ["add_note"] },
    ];
    expect(await post("/v1/questions", batch({ questions }))).toBe(204);
    expect((await stored()).map((row) => row.question)).toEqual(["aaja ko mausam"]);
    expect(await env.DB.prepare("SELECT * FROM weeks").first<unknown>()).toEqual({ week: "2026-12-28", stored: 1, held: 2, clip_bytes: 0 });
  });

  test("is refused whole when it isn't what the app sends", async () => {
    for (const changes of [
      { sender: "me" },
      { sender: "c232ab00-9414-11ec-b3c8-9f68deced846" },
      { batch: undefined },
      { version: "1" },
      { model: "../x" },
      { language: "hi" },
      { questions: [] },
      { questions: "aaja" },
      { questions: Array(51).fill(weather) },
      { questions: [weather, null] },
      { questions: [{ ...weather, question: 1 }] },
      { questions: [{ ...weather, actions: "get_weather" }] },
      { questions: [{ ...weather, actions: ["a,b"] }] },
      { questions: [{ ...weather, actions: Array(9).fill("get_weather") }] },
      { questions: [{ ...weather, ending: "liked" }] },
      { questions: [{ ...weather, spoken: 1 }] },
    ]) {
      expect([changes, await post("/v1/questions", batch(changes))]).toEqual([changes, 422]);
    }
    expect(await post("/v1/questions", "[]")).toBe(422);
    expect(await post("/v1/questions", "null")).toBe(422);
    expect(await post("/v1/questions", "{")).toBe(400);
    expect(await post("/v1/questions", JSON.stringify(batch({ note: "x".repeat(70_000) })))).toBe(413);
    expect(await stored()).toEqual([]);
  });

  test("keeps nothing it doesn't know", async () => {
    await post("/v1/questions", batch({ name: "x", questions: [{ ...weather, answer: "18 degrees" }] }));
    expect(JSON.stringify(await stored())).not.toContain("18 degrees");
  });

  test("of the largest size fits", async () => {
    const question = `${"मौसम ".repeat(31)}कति`;
    expect(await post("/v1/questions", batch({ questions: Array(50).fill({ ...weather, question }) }))).toBe(204);
    expect((await stored()).length).toBe(50);
  });

  test("waits when its sender sent enough this week", async () => {
    const sender = crypto.randomUUID();
    const questions = Array(50).fill(weather);
    for (let sent = 0; sent < MAX_SENDER_WEEK; sent += 50) {
      expect(await post("/v1/questions", batch({ sender, questions }))).toBe(204);
    }
    expect(await post("/v1/questions", batch({ sender }))).toBe(429);
    expect(await post("/v1/questions", batch({ sender }), NOW + 7 * DAY)).toBe(204);
    expect(await post("/v1/questions", batch())).toBe(204);
  });

  test("waits when everyone together sent enough this week", async () => {
    await env.DB.prepare("INSERT INTO weeks VALUES (?, ?, 0, 0)").bind(weekOf(NOW), MAX_WEEK).run();
    expect(await post("/v1/questions", batch())).toBe(429);
    expect(await stored()).toEqual([]);
  });
});

describe("a clip", () => {
  const heard = { ...weather, spoken: true };

  async function sendClip(name: string, sound: Uint8Array<ArrayBuffer> = CLIP, now = NOW): Promise<number> {
    const request = new Request("https://example.com/v1/clip", { method: "POST", headers: { "x-clip": name }, body: sound });
    return (await answer(request, env, now)).status;
  }

  async function sent(questions: unknown[]): Promise<string> {
    const day = batch({ questions });
    expect(await post("/v1/questions", day)).toBe(204);
    return `${day.sender}/${day.batch}`;
  }

  test("is stored beside its question, once", async () => {
    // The first is private and thrown away, and the second keeps its place.
    const day = await sent([{ ...heard, question: "sita ko rashifal" }, heard]);
    expect(await sendClip(`${day}/1`)).toBe(204);
    expect(await sendClip(`${day}/1`)).toBe(204);
    expect(await sendClip(`${day}/0`)).toBe(404);
    const row = await env.DB.prepare(
      "SELECT question, sound FROM clips JOIN questions USING (sender, batch, position)",
    ).all<{ question: string; sound: number[] }>();
    expect(row.results.length).toBe(1);
    expect(row.results[0]?.question).toBe("aaja ko mausam");
    expect(new Uint8Array(row.results[0]?.sound ?? [])).toEqual(CLIP);
    expect(await env.DB.prepare("SELECT clip_bytes FROM weeks").first<number>("clip_bytes")).toBe(CLIP.length);
  });

  test("is refused without a question it may belong to", async () => {
    const day = await sent([
      weather,
      { ...heard, question: "[?] ko mausam" },
      { ...heard, question: "aaja k khane", actions: [] },
    ]);
    for (const position of [0, 1, 2, 3]) expect(await sendClip(`${day}/${position}`)).toBe(404);
    expect(await sendClip(`${crypto.randomUUID()}/${crypto.randomUUID()}/0`)).toBe(404);
    for (const name of ["", day, `${day}/x`, `${day}/0/0`, "a/b/0"]) expect(await sendClip(name)).toBe(422);
  });

  test("is refused when it is anything but a short Opus clip", async () => {
    const day = await sent([heard]);
    expect(clipSeconds(CLIP)).toBeCloseTo(2, 1);
    expect(clipSeconds(LONG_CLIP)).toBeCloseTo(16, 1);
    for (const sound of [
      new Uint8Array(),
      new Uint8Array(1_000),
      CLIP.slice(0, -1),
      new Uint8Array([...CLIP, 1]),
      CLIP.slice(100),
      LONG_CLIP,
    ]) {
      expect(await sendClip(`${day}/0`, sound)).toBe(422);
    }
    expect(await sendClip(`${day}/0`, new Uint8Array(70_000))).toBe(413);
  });

  test("waits when everyone together sent enough this week", async () => {
    const day = await sent([heard]);
    await env.DB.prepare("UPDATE weeks SET clip_bytes = ?").bind(MAX_CLIP_BYTES_WEEK).run();
    expect(await sendClip(`${day}/0`)).toBe(429);
    expect(await sendClip(`${day}/0`, CLIP, NOW + 7 * DAY)).toBe(204);
  });

  test("goes with its sender, and by itself after a year", async () => {
    const count = () => env.DB.prepare("SELECT COUNT(*) AS n FROM clips").first<number>("n");
    const mine = await sent([heard]);
    const theirs = await sent([heard]);
    await sendClip(`${mine}/0`);
    await sendClip(`${theirs}/0`);
    await post("/v1/forget", { sender: mine.split("/")[0] });
    expect(await count()).toBe(1);
    const monday = Date.parse(weekOf(NOW));
    await tidy(env, monday + KEEP_CLIP_DAYS * DAY - 1);
    expect(await count()).toBe(1);
    await tidy(env, monday + KEEP_CLIP_DAYS * DAY);
    expect(await count()).toBe(0);
    expect((await stored()).length).toBe(1);
  });
});

describe("deleting", () => {
  test("takes all of one sender and nobody else's", async () => {
    const mine = batch();
    const theirs = batch();
    await post("/v1/questions", mine);
    await post("/v1/questions", { ...mine, batch: crypto.randomUUID() });
    await post("/v1/questions", theirs);
    expect(await post("/v1/forget", { sender: mine.sender })).toBe(204);
    expect((await stored()).map((row) => row.sender)).toEqual([theirs.sender]);
    expect(await post("/v1/forget", { sender: mine.sender })).toBe(204);
    for (const bad of [null, [], {}, { sender: "%" }]) expect(await post("/v1/forget", bad)).toBe(422);
  });

  test("takes a week before any of it is over two years old", async () => {
    const monday = Date.parse(weekOf(NOW));
    await post("/v1/questions", batch(), monday);
    await tidy(env, monday + KEEP_DAYS * DAY - 1);
    expect((await stored()).length).toBe(1);
    await tidy(env, monday + KEEP_DAYS * DAY);
    expect(await stored()).toEqual([]);
  });
});

test("nothing can be read", async () => {
  for (const path of ["/v1/questions", "/v1/clip", "/v1/forget"]) {
    expect((await answer(new Request(`https://example.com${path}`), env)).status).toBe(405);
  }
  expect((await answer(new Request("https://example.com/"), env)).status).toBe(404);
});

test("weeks begin on Monday, in UTC", () => {
  expect(weekOf(Date.UTC(2026, 11, 28))).toBe("2026-12-28");
  expect(weekOf(Date.UTC(2027, 0, 3, 23, 59))).toBe("2026-12-28");
  expect(weekOf(Date.UTC(2027, 0, 4))).toBe("2027-01-04");
});

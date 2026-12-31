/**
 * What the assistant's window asks of the shell, answered from recordings.
 *
 * `data/replies.json` is what the real model said to each question of
 * `fixtures/assistant/`, read and checked by the app's own code; only the ones
 * it got right are in it. Nothing here understands anything: a question that
 * isn't in the recording is told to the page as unknown, never guessed at.
 *
 * Dates are today's, from `data/days.json`, which the calendar engine wrote.
 * Prices, the weather and the rashifal are the recording the rest of the site
 * shows, and a price keeps the day it was recorded on; see `../data/`.
 */
import directoryUrl from "../../../../data/config/directory.json?url";
import type { AssistantReply } from "../../../desktop/src/types/api/AssistantReply";
import type { AssistantSetting } from "../../../desktop/src/types/api/AssistantSetting";
import type { AssistantYes } from "../../../desktop/src/types/api/AssistantYes";
import type { NepaliDate } from "../../../desktop/src/types/api/NepaliDate";
import samples from "virtual:samples";
import daysUrl from "./data/days.json?url";
import repliesUrl from "./data/replies.json?url";
import { emit } from "./event";
import { empty, example, look, pressed, takeWhatIsSaid, tell, VOICE_STEP_MS, type Voice } from "./page";
import { sounds } from "./spelling";
import { TOGETHER } from "./together";

/** What a command reports back on while it runs. */
export class Channel<T> {
  onmessage: (message: T) => void = () => {};
}
export const isTauri = () => false;

type Args = Record<string, unknown> | undefined;

interface Day {
  conversion: { nepali: NepaliDate; gregorian: string };
  event: unknown;
  tithi: { en: string; ne: string } | null;
}
interface From {
  from: string;
  answer: unknown;
}
interface Days {
  days: Day[];
  festivals: Record<string, From[]>;
  festivalOf: Record<string, string>;
  nextHoliday: From[];
  places: Record<string, unknown[]>;
}

const read = <T>(url: string): Promise<T> => fetch(url).then((response) => response.json());
const calendar = read<Days>(daysUrl);
const replies = read<Record<string, AssistantReply[]>>(repliesUrl).then((all) => {
  const bySound = new Map<string, AssistantReply[]>();
  for (const [text, reply] of Object.entries(all)) bySound.set(sounds(text), reply);
  for (const [text, each] of Object.entries(TOGETHER)) {
    bySound.set(sounds(text), each.flatMap((one) => all[one] ?? []));
  }
  return bySound;
});

/** The day the model was asked on. */
const ASKED_ON: NepaliDate = { year: 2083, month: 9, day: 14 };

const KATHMANDU = new Intl.DateTimeFormat("en-CA", { timeZone: "Asia/Kathmandu" });
const todayIso = () => KATHMANDU.format(new Date());
const DAY_MS = 86_400_000;
const daysFrom = (from: string, to: string) =>
  Math.round((Date.parse(to) - Date.parse(from)) / DAY_MS);

const same = (a: NepaliDate, b: NepaliDate) =>
  a.year === b.year && a.month === b.month && a.day === b.day;

async function dayOn(iso: string): Promise<Day | undefined> {
  const { days } = await calendar;
  return days.find(({ conversion }) => conversion.gregorian === iso);
}

/** The same reply, had it been asked today: "tomorrow" is tomorrow's date. */
async function asOfToday<T>(value: T): Promise<T> {
  const { days } = await calendar;
  const at = (date: NepaliDate) => days.findIndex((day) => same(day.conversion.nepali, date));
  const later =
    days.findIndex((day) => day.conversion.gregorian === todayIso()) - at(ASKED_ON);
  const moved = (held: unknown): unknown => {
    if (Array.isArray(held)) return held.map(moved);
    if (held === null || typeof held !== "object") return held;
    const { year, month, day } = held as Partial<NepaliDate>;
    if (year && month && day) {
      return days[at({ year, month, day }) + later]?.conversion.nepali ?? held;
    }
    return Object.fromEntries(Object.entries(held).map(([name, each]) => [name, moved(each)]));
  };
  return moved(value) as T;
}

/** What was so on `today`, with the days to go counted from it. */
function since(changes: From[] | undefined, today: string): unknown {
  const counted = (held: unknown): unknown => {
    if (Array.isArray(held)) return held.map(counted);
    if (held === null || typeof held !== "object") return held;
    const all = Object.fromEntries(Object.entries(held).map(([name, each]) => [name, counted(each)]));
    return "days_away" in all
      ? { ...all, days_away: daysFrom(today, String(all.gregorian)) }
      : all;
  };
  return counted(changes?.filter(({ from }) => from <= today).at(-1)?.answer ?? null);
}

/** A change to one of the window's own settings, as it is on this page now. */
function fromHere(reply: AssistantReply): AssistantReply {
  if (reply.kind !== "act" || reply.action.kind !== "change") return reply;
  const { change } = reply.action;
  if (change.kind !== "changeSetting" || change.setting.kind !== "set") return reply;
  const { name, to } = change.setting;
  const now = { theme: look.theme, accent: look.accent }[name as string];
  if (!now) return reply;
  const setting: AssistantSetting = {
    ...change.setting,
    from: { kind: "choice", choice: now },
  };
  if (to.kind === "choice" && to.choice === now) {
    return {
      kind: "act",
      action: { kind: "look", look: { kind: "already", setting, page: "/settings?tab=display" } as never },
      missing: null,
    };
  }
  return { ...reply, action: { kind: "change", change: { ...change, setting } } };
}

/** What is left of the last request. */
let left: AssistantReply[] = [];

async function ask(text: string): Promise<AssistantReply> {
  const found = (await replies).get(sounds(text));
  tell({ kind: "asked", text, known: Boolean(found) });
  if (!found) {
    // The page says so. The window can't: in the app it would have tried.
    await empty();
    return new Promise(() => {});
  }
  const [first, ...rest] = await asOfToday(found);
  left = rest;
  await wait(520);
  return first ? fromHere(first) : { kind: "beyond" };
}

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** How a sentence nobody recorded might sound: only something for the line to
 * move with. */
function madeUp(words: string[]): Voice {
  const voice: Voice = { loudness: Array(5).fill(0.06), words: [] };
  for (const word of words) {
    voice.words.push(voice.loudness.length * VOICE_STEP_MS);
    const long = 3 + Math.min(5, word.length);
    for (let i = 0; i < long; i++) {
      const swell = Math.sin((Math.PI * (i + 0.6)) / long);
      voice.loudness.push(0.25 + 0.75 * swell * (0.6 + Math.random() * 0.4));
    }
  }
  return voice;
}

const PAUSE_STEPS = 9;

/** Hears a sentence as the microphone would, by the clock: a page that plays
 * the recording has to stay in time with it. */
async function listen(microphone: Channel<unknown>) {
  const asked = takeWhatIsSaid();
  if (!asked) tell({ kind: "microphone" });
  const { text, voice } = asked ?? example;
  const words = text.split(" ");
  const { loudness, words: starts } = voice ?? madeUp(words);
  const began = performance.now();
  let heard = 0;
  for (;;) {
    const passed = performance.now() - began;
    const step = Math.floor(passed / VOICE_STEP_MS);
    const after = step - loudness.length;
    if (after >= PAUSE_STEPS) break;
    const loud = loudness[step] ?? 0.05;
    const now = starts.filter((start) => start <= passed).length;
    if (now > heard) {
      heard = now;
      microphone.onmessage({ kind: "words", text: words.slice(0, heard).join(" ") });
    }
    microphone.onmessage({
      kind: "hears",
      loudness: loud,
      voice: heard > 0,
      pause: Math.max(0, after / PAUSE_STEPS),
    });
    tell({ kind: "loud", loudness: loud, heard });
    await wait(VOICE_STEP_MS);
  }
  microphone.onmessage({ kind: "closed" });
  tell({ kind: "loud", loudness: 0, heard: words.length });
  return { kind: "words", text };
}

/** How to take back each change, by its number. */
const undo: (() => void)[] = [];

function set(name: string, to: string) {
  const was = look[name as "theme" | "accent"];
  const put = (value: string, at: typeof pressed) => {
    look[name as "theme" | "accent"] = value;
    void emit("sajilo://settings-changed");
    tell({ kind: "changed", name, to: value, at });
  };
  put(to, pressed);
  return () => put(was, pressed);
}

function confirm(yes: AssistantYes): number {
  let back = () => {};
  if (yes.kind === "changeSetting" && yes.setting.kind === "set") {
    const { name, to } = yes.setting;
    if (to.kind === "choice" && (name === "theme" || name === "accent")) back = set(name, to.choice);
  }
  if (yes.kind === "savePlan") {
    const { title, time } = yes.plan;
    tell({ kind: "saved", plan: { title, time } });
  }
  undo.push(back);
  return undo.length - 1;
}

/** The card of a plan the page asks for, `?title=…&at=17:00`, worded as
 * `sajilo_core::notify` words one that is due now. */
function reminder() {
  const asked = new URLSearchParams(window.location.search);
  return {
    reminder: {
      id: "sajilo.plan.1",
      kind: "plan",
      title: asked.get("title") ?? "",
      body: `Now, ${asked.get("at") ?? ""}`,
      fireAt: new Date().toISOString(),
    },
    also: [],
    waiting: 0,
    preview: false,
  };
}

const HERE = {
  agreed: true,
  have: ["understands", "hears"],
  queue: [],
  complete: true,
  download: { kind: "idle" },
  percent: 100,
  partPercent: 100,
  first: false,
  offer: false,
  version: null,
  update: null,
  updatesItself: true,
  englishLetters: null,
};

/** From the recording, as though it had been fetched just now. The day a price
 * is from, `sourceTimestamp`, stays the day it was. */
const sample = (command: string): unknown =>
  JSON.parse(JSON.stringify(samples[command] ?? null), (name, held) =>
    name === "fetchedAt" ? new Date().toISOString() : held,
  );

async function answer(command: string, args: Args): Promise<unknown> {
  switch (command) {
    case "assistant_info":
      return { ready: true, hears: true, speaks: false, standIn: false, build: null };
    case "assistant_parts":
      return HERE;
    case "assistant_fit":
      tell({ kind: "height", height: Number(args?.height) });
      return false;
    case "assistant_glass":
      return false;
    case "fit_card":
      tell({ kind: "height", height: Number(args?.height) });
      return null;
    case "current_reminder":
      return reminder();
    case "dismiss_reminder":
      tell({ kind: "closed" });
      return null;
    case "assistant_ask":
      return ask(String(args?.request));
    case "assistant_next": {
      const next = left.shift();
      return next ? fromHere(next) : null;
    }
    case "assistant_listen":
      return listen(args?.microphone as Channel<unknown>);
    case "assistant_confirm":
      return confirm(args?.yes as AssistantYes);
    case "assistant_undo":
      undo[Number(args?.id)]?.();
      tell({ kind: "undone" });
      return null;
    case "open_screen":
      tell({ kind: "opened" });
      return null;
    case "assistant_hide":
      tell({ kind: "closed" });
      return empty();
    case "today": {
      const day = await dayOn(todayIso());
      return day?.conversion;
    }
    case "bs_to_ad": {
      const date = { year: args?.year, month: args?.monthNumber, day: args?.day } as NepaliDate;
      const { days } = await calendar;
      return days.find(({ conversion }) => same(conversion.nepali, date))?.conversion;
    }
    case "ad_to_bs": {
      const pad = (part: unknown) => String(part).padStart(2, "0");
      const day = await dayOn(
        `${args?.year}-${pad(args?.monthNumber)}-${pad(args?.day)}`,
      );
      return day?.conversion;
    }
    case "events_for": {
      const date = { year: args?.year, month: args?.monthNumber, day: args?.day } as NepaliDate;
      const { days } = await calendar;
      return days.find(({ conversion }) => same(conversion.nepali, date))?.event ?? null;
    }
    case "panchanga_for": {
      const day = await dayOn(String(args?.isoDate));
      return { almanac: { tithi: day?.tithi ?? null } };
    }
    case "find_festival":
      return since((await calendar).festivals[String(args?.name)], todayIso());
    case "festival_of":
      return (await calendar).festivalOf[String(args?.name)] ?? null;
    case "next_holiday":
      return since((await calendar).nextHoliday, todayIso());
    case "world_places":
      return (await calendar).places[String(args?.name)] ?? [];
    case "config_directory":
      return { directory: await read(directoryUrl) };
    case "get_setting":
      if (args?.key === "theme") return look.theme;
      if (args?.key === "accent") return look.accent;
      if (args?.key === "language") return "en";
      if (args?.key === "numeralStyle") return "latin";
      return null;
    default:
      return sample(command);
  }
}

export async function invoke<T>(command: string, args?: Args): Promise<T> {
  return (await answer(command, args)) as T;
}

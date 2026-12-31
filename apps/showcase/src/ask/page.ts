/**
 * How the site's page and the window in its frame talk. The page asks in the
 * visitor's place, by the same keys and buttons a visitor would press; the
 * window tells what came of it.
 */
import { emit } from "./event";

export type Tells =
  /** The window is up and can be asked. */
  | { kind: "ready" }
  /** As tall as what it shows now. */
  | { kind: "height"; height: number }
  /** Something was asked. `known` is false for what isn't in the recording. */
  | { kind: "asked"; text: string; known: boolean }
  /** The visitor pressed or typed something in it. */
  | { kind: "touched" }
  /** The microphone was pressed by the visitor. */
  | { kind: "microphone" }
  /** How loud the voice it hears is now, 0 to 1, and which word it is at. */
  | { kind: "loud"; loudness: number; heard: number }
  /** One of its settings is now `to`; `at` is the button's place in it. */
  | { kind: "changed"; name: string; to: string; at: { x: number; y: number } | null }
  | { kind: "saved"; plan: { title: string; time: { hour: number; minute: number } | null } }
  | { kind: "undone" }
  /** A screen of the app was asked for, which the site doesn't have. */
  | { kind: "opened" }
  | { kind: "closed" };

export type Wants =
  | { kind: "ask"; text: string; slowly: boolean }
  /** `voice` is the recording the page plays, for the line and the words to
   * keep time with it. */
  | { kind: "hear"; text: string; voice?: Voice }
  /** What the visitor's own press of the microphone plays. */
  | { kind: "example"; text: string; voice: Voice }
  | { kind: "theme"; theme: "light" | "dark"; accent: string }
  | { kind: "empty" }
  | { kind: "focus" };

export interface Voice {
  /** How loud it is at every `VOICE_STEP_MS`, 0 to 1. */
  loudness: number[];
  /** When each word begins, in milliseconds. */
  words: number[];
}
export const VOICE_STEP_MS = 60;

const MARK = "sajilo-ask";
const KEY_MS = 42;

export function tell(what: Tells) {
  if (window.parent !== window) window.parent.postMessage({ [MARK]: what }, window.location.origin);
}

/** Where on the window the last press was, for what grows out of it. */
export let pressed: { x: number; y: number } | null = null;

/** What the microphone is about to hear, when the page asks for it. */
let toHear: { text: string; voice?: Voice } | null = null;
/** What it plays for a visitor, whom a page can't hear. */
export let example: { text: string; voice?: Voice } = { text: "आज कति गते हो" };
export const takeWhatIsSaid = () => {
  const said = toHear;
  toHear = null;
  return said;
};

/** What the page picked for the window, for the settings it reads. */
export const look = {
  theme: new URLSearchParams(window.location.search).get("theme") ?? "dark",
  accent: "marigold",
};

const box = () => document.querySelector("textarea");
let typing = 0;

/** React only hears of a value that was set the browser's own way. */
function write(into: HTMLTextAreaElement, text: string) {
  const { set } = Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value") ?? {};
  set?.call(into, text);
  into.dispatchEvent(new Event("input", { bubbles: true }));
}

/** Back to the bar alone. */
export const empty = () => emit("sajilo://assistant-hidden");

async function ask(text: string, slowly: boolean) {
  typing += 1;
  const mine = typing;
  await empty();
  await new Promise((done) => setTimeout(done, 60));
  const letters = [...new Intl.Segmenter().segment(text)].map(({ segment }) => segment);
  let written = slowly ? "" : text;
  for (const letter of slowly ? letters : []) {
    const into = box();
    if (mine !== typing || !into) return;
    written += letter;
    write(into, written);
    await new Promise((done) => setTimeout(done, KEY_MS));
  }
  if (mine !== typing) return;
  const into = box();
  if (!into) return;
  if (!slowly) write(into, text);
  await new Promise((done) => setTimeout(done, slowly ? 260 : 30));
  if (mine === typing) into.form?.requestSubmit();
}

let inUse = false;

/** The window always takes the keyboard. In a frame that would pull the page
 * to it and away from whoever is reading, so here it waits to be touched. */
export function keepTheKeyboard() {
  const { focus } = HTMLElement.prototype;
  HTMLElement.prototype.focus = function () {
    if (inUse) focus.call(this, { preventScroll: true });
  };
}

export function listenToPage() {
  window.addEventListener("blur", () => {
    inUse = false;
  });
  window.addEventListener("message", ({ origin, data }) => {
    if (origin !== window.location.origin) return;
    const wants = (data as { [MARK]?: Wants } | null)?.[MARK];
    if (!wants) return;
    if (wants.kind === "ask") void ask(wants.text, wants.slowly);
    else if (wants.kind === "hear") {
      typing += 1;
      toHear = wants;
      // The same as its shortcut, pressed in it.
      void emit("sajilo://assistant-shown", true);
    } else if (wants.kind === "example") example = wants;
    else if (wants.kind === "empty") {
      typing += 1;
      void empty();
    } else if (wants.kind === "focus") {
      inUse = true;
      box()?.focus();
    } else {
      look.theme = wants.theme;
      look.accent = wants.accent;
      void emit("sajilo://settings-changed");
    }
  });
  for (const press of ["pointerdown", "keydown"] as const) {
    window.addEventListener(
      press,
      (event) => {
        if (!event.isTrusted) return;
        typing += 1;
        inUse = true;
        if (event instanceof PointerEvent) pressed = { x: event.clientX, y: event.clientY };
        else pressed = null;
        tell({ kind: "touched" });
      },
      { capture: true },
    );
  }
  tell({ kind: "ready" });
}

/**
 * How the site's page and the window in its frame talk. The page asks in the
 * visitor's place, by the same keys and buttons a visitor would press; the
 * window tells what came of it.
 */
import { emitHere, passOn } from "./event";
import { askHowThingsStand, set, startAfresh } from "./kept";
import { playOnThePage } from "./voice";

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
  /** It answers aloud: the page plays `sound`, which is this loud from step to
   * step, and says when it is over. */
  | { kind: "says"; sound: string; loudness: number[] }
  /** It was stopped, or something else was asked. */
  | { kind: "hushed" }
  /** One of its settings is now `to`; `at` is the button's place in it. */
  | { kind: "changed"; name: string; to: string; at: { x: number; y: number } | null }
  | { kind: "saved"; plan: { title: string; time: { hour: number; minute: number } | null } }
  | { kind: "undone" }
  /** A screen of the app was asked for. */
  | { kind: "opened" }
  /** An event of the shell, for the page's other windows. */
  | { kind: "shell"; name: string; payload: unknown }
  | { kind: "closed" };

export type Wants =
  | { kind: "ask"; text: string; slowly: boolean }
  /** `voice` is the recording the page plays, for the line and the words to
   * keep time with it. What is heard `aloud` is also answered aloud. */
  | { kind: "hear"; text: string; voice?: Voice; aloud?: boolean }
  /** What it said has been played. */
  | { kind: "said" }
  /** What the visitor's own press of the microphone plays. */
  | { kind: "example"; text: string; voice: Voice }
  | { kind: "theme"; theme: "light" | "dark"; accent: string }
  /** Presses the yes of the card on show, or of the one on its way. */
  | { kind: "yes" }
  /** Puts back all that was changed here. */
  | { kind: "afresh" }
  /** Has the app open this screen. */
  | { kind: "go"; route: string }
  | { kind: "shell"; name: string; payload: unknown }
  | { kind: "empty" }
  | { kind: "focus" };

export interface Voice {
  /** How loud it is at every `VOICE_STEP_MS`, 0 to 1. */
  loudness: number[];
  /** When each word begins, in milliseconds. */
  words: number[];
}
export const VOICE_STEP_MS = 60;

interface Heard {
  text: string;
  voice?: Voice;
  aloud?: boolean;
}

const MARK = "sajilo-ask";
const KEY_MS = 42;

export function tell(what: Tells) {
  if (window.parent !== window) window.parent.postMessage({ [MARK]: what }, window.location.origin);
}

/** Where on the window the last press was, for what grows out of it. */
export let pressed: { x: number; y: number } | null = null;

/** What the microphone is about to hear, when the page asks for it. */
let toHear: Heard | null = null;
/** What it plays for a visitor, whom a page can't hear. */
export let example: Heard = { text: "आज कति गते हो", aloud: true };
export const takeWhatIsSaid = () => {
  const said = toHear;
  toHear = null;
  return said;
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
export const empty = () => emitHere("sajilo://assistant-hidden");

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

async function hear(what: Heard) {
  typing += 1;
  const mine = typing;
  // Over a card that waits for its yes it wouldn't listen.
  await empty();
  await wait(60);
  if (mine !== typing) return;
  toHear = what;
  // The same as its shortcut, pressed in it.
  void emitHere("sajilo://assistant-shown", true);
}

/** How long a card is read before its yes is pressed, and how long that is
 * waited for. */
const READ_MS = 900;
const PATIENCE_MS = 4000;
/** The only gold button with words on it; see `TONES` in the assistant. */
const YES = "button.bg-accent-fill.font-semibold";

/** Presses the gold button in the visitor's place, with a finger to see. */
async function sayYes() {
  const mine = typing;
  const until = performance.now() + PATIENCE_MS;
  let button: HTMLButtonElement | null = null;
  while (!button && performance.now() < until) {
    await wait(80);
    button = document.querySelector<HTMLButtonElement>(YES);
  }
  await wait(READ_MS);
  if (mine !== typing || !button?.isConnected) return;
  const { left, top, width, height } = button.getBoundingClientRect();
  pressed = { x: left + width / 2, y: top + height / 2 };
  const finger = document.createElement("span");
  finger.className = "finger";
  finger.style.left = `${pressed.x}px`;
  finger.style.top = `${pressed.y}px`;
  document.body.append(finger);
  await wait(420);
  finger.remove();
  if (mine === typing) button.click();
}

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));

let inUse = false;

/** Tells the window that what it said has been played. */
let over = () => {};
export function speakThroughThePage() {
  over = playOnThePage(
    (what) => tell({ kind: "says", ...what }),
    () => tell({ kind: "hushed" }),
  );
}

/** The window always takes the keyboard. In a frame that would pull the page
 * to it and away from whoever is reading, so here it waits to be touched. */
export function keepTheKeyboard() {
  const { focus } = HTMLElement.prototype;
  HTMLElement.prototype.focus = function () {
    if (inUse) focus.call(this, { preventScroll: true });
  };
  // Selecting what is in a box takes the keyboard as well.
  for (const box of [HTMLInputElement.prototype, HTMLTextAreaElement.prototype]) {
    const { select } = box;
    box.select = function () {
      if (inUse) select.call(this);
    };
  }
}

/** The page scrolls under the pointer until the window is used: what is in it
 * would otherwise catch the wheel on the way. */
function use(on: boolean) {
  inUse = on;
  document.documentElement.toggleAttribute("data-in-use", on);
}

export function listenToPage() {
  passOn((name, payload) => tell({ kind: "shell", name, payload }));
  void askHowThingsStand();
  window.addEventListener("blur", () => use(false));
  window.addEventListener("message", ({ origin, data }) => {
    if (origin !== window.location.origin) return;
    const wants = (data as { [MARK]?: Wants } | null)?.[MARK];
    if (!wants) return;
    if (wants.kind === "ask") void ask(wants.text, wants.slowly);
    else if (wants.kind === "hear") void hear(wants);
    else if (wants.kind === "example") example = { ...wants, aloud: true };
    else if (wants.kind === "said") over();
    else if (wants.kind === "empty") {
      typing += 1;
      void empty();
    } else if (wants.kind === "focus") {
      use(true);
      box()?.focus();
    } else if (wants.kind === "yes") void sayYes();
    else if (wants.kind === "afresh") startAfresh();
    else if (wants.kind === "go") void emitHere("sajilo://navigate", wants.route);
    else if (wants.kind === "shell") void emitHere(wants.name, wants.payload);
    else set({ theme: wants.theme, accent: wants.accent });
  });
  for (const press of ["pointerdown", "keydown"] as const) {
    window.addEventListener(
      press,
      (event) => {
        if (!event.isTrusted) return;
        typing += 1;
        use(true);
        if (event instanceof PointerEvent) pressed = { x: event.clientX, y: event.clientY };
        else pressed = null;
        tell({ kind: "touched" });
      },
      { capture: true },
    );
  }
  tell({ kind: "ready" });
}

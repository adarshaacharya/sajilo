// What moves on /assistant. The scroll picks the scene; the scene says what the
// window is asked and where it stands. The window is the app's own, in a
// frame, and the two talk as `apps/showcase/src/ask/page.ts` describes.
import type { Tells, Wants } from "../../../showcase/src/ask/page";
import { VOICES } from "../data/assistant-voices";
import { ridgelines } from "./ridgelines";

const MARK = "sajilo-ask";
const find = <T extends HTMLElement>(name: string) => document.querySelector<T>(`[data-${name}]`)!;
const all = (name: string, within: ParentNode = document) => [
  ...within.querySelectorAll<HTMLElement>(`[data-${name}]`),
];

const root = document.documentElement;
const track = find("track");
const stage = find("stage");
const canvas = find<HTMLCanvasElement>("threads");
const place = find("window-place");
const frame = find<HTMLIFrameElement>("window-frame");
const hint = find("hint");
const hintWords = find("hint-words");
const hintAsks = find("hint-asks");
const wall = find("wall");
const note = find("note");
const further = find("further");
const keys = find("keys");
const reminder = find<HTMLIFrameElement>("reminder");
const scenes = all("scene");
const calm = matchMedia("(prefers-reduced-motion: reduce)").matches;
const first: string[] = JSON.parse(track.dataset.first!);

const onlyIf = (el: HTMLElement, name: string, on: boolean) => {
  if (on) el.dataset[name] = "";
  else delete el.dataset[name];
};

/* ------------------------------------------------------------- The window */

const theme = () =>
  root.dataset.theme ?? (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark");
const accent = () => root.dataset.accent ?? "marigold";

let ready = false;
/** Set while the reader is using the window: nothing is typed over them. */
let theirs = false;

const want = (what: Wants) =>
  frame.contentWindow?.postMessage({ [MARK]: what }, location.origin);
const wantLook = () =>
  want({ kind: "theme", theme: theme() === "light" ? "light" : "dark", accent: accent() });

/** Every wait of the scene on show; a new scene drops them. */
let waits: ReturnType<typeof setTimeout>[] = [];
const later = (ms: number, then: () => void) => waits.push(setTimeout(then, ms));
const drop = () => {
  waits.forEach(clearTimeout);
  waits = [];
};

function ask(text: string, slowly = !calm) {
  onlyIf(place, "away", false);
  say(null);
  want({ kind: "ask", text, slowly });
}

/** A line under the window, when the page has to explain itself. */
function say(words: string | null, asks = false) {
  onlyIf(hint, "on", words !== null);
  hint.inert = words === null;
  if (words !== null) hintWords.textContent = words;
  hintAsks.hidden = !asks;
}

/* -------------------------------------------------------------- The voices */

const EXAMPLE = "date";
const voices = new Map(
  Object.keys(VOICES).map((name) => {
    const sound = new Audio(`/assets/voices/${name}.mp3`);
    sound.preload = "auto";
    return [name, sound];
  }),
);
/** The recording that starts with the window's next word of hearing. */
let cued: HTMLAudioElement | undefined;

/** Gets a recording ready while the press that asked for it still counts:
 * browsers play sound only on a press. */
function cue(name: string) {
  hush();
  const sound = voices.get(name);
  if (!sound) return;
  sound.muted = true;
  void sound
    .play()
    .then(() => {
      if (cued === sound) sound.pause();
    })
    .catch(() => {});
  cued = sound;
}

function start() {
  const sound = cued;
  if (!sound) return;
  cued = undefined;
  sound.currentTime = 0;
  sound.muted = false;
  void sound.play().catch(() => {});
}

function hush() {
  cued = undefined;
  for (const sound of voices.values()) sound.pause();
}

/** Has the window hear a recording, aloud when the reader asked for it. */
function hear(name: string) {
  const { text, ...voice } = VOICES[name]!;
  onlyIf(place, "away", false);
  say(null);
  want({ kind: "hear", text, voice });
}

/* -------------------------------------------------------------- The scenes */

let at = -1;

const words = (scene: HTMLElement | undefined) => [...(scene?.querySelectorAll<HTMLElement>("h2 > span") ?? [])];

/** The words the window has heard so far, lit in the headline. */
function light(heard: number) {
  words(scenes[at]).forEach((word, i) => onlyIf(word, "heard", i < heard));
}

/** Types one question after another, until the reader takes over. */
function play(questions: string[]) {
  const [next, ...rest] = questions;
  if (!next || theirs) return;
  ask(next);
  if (rest.length > 0) later(next.length * 46 + 3600, () => play(rest));
}

function press() {
  const caps = all("key", keys);
  caps.forEach((cap, i) => later(i * 150, () => onlyIf(cap, "down", true)));
  later(560, () => {
    caps.forEach((cap) => onlyIf(cap, "down", false));
    ask(scenes[at]?.dataset.says ?? "");
  });
}

function begin(scene: HTMLElement) {
  const { scene: kind, says } = scene.dataset;
  const { light: toLight = "", dark: toDark = "" } = scene.dataset;
  if (kind === "open") play(calm ? first.slice(0, 1) : first);
  else if (kind === "hear" && says) {
    if (calm) {
      light(Infinity);
      ask(says);
    } else {
      light(0);
      const recorded = scene.querySelector<HTMLElement>("[data-voice]")?.dataset.voice;
      if (recorded) hear(recorded);
      else {
        onlyIf(place, "away", false);
        want({ kind: "hear", text: says });
      }
    }
  } else if (kind === "ask") ask(says ?? (theme() === "light" ? toDark : toLight));
  else if (kind === "wall") play([wall.querySelector("button")?.dataset.ask ?? ""]);
  else if (kind === "keys") later(calm ? 0 : 900, press);
}

function show(next: number) {
  const scene = scenes[next];
  if (!scene || next === at) return;
  at = next;
  drop();
  hush();
  theirs = false;
  say(null);
  scenes.forEach((each, i) => {
    onlyIf(each, "on", i === next);
    each.inert = i !== next;
  });
  const kind = scene.dataset.scene;
  onlyIf(wall, "on", kind === "wall");
  wall.inert = kind !== "wall";
  onlyIf(note, "off", kind === "done");
  onlyIf(further, "on", kind === "open");
  onlyIf(reminder, "on", false);
  onlyIf(place, "away", !ready || kind === "keys" || kind === "done");
  place.inert = kind === "done";
  for (const chip of all("other-theme", scene)) chip.textContent = otherTheme();
  onlyIf(canvas, "dim", kind === "wall");
  stand();
  if (!ready) return;
  want({ kind: "empty" });
  // Not for scenes that are only passed on the way.
  later(calm ? 0 : 420, () => begin(scene));
}

/** Puts the window under the scene's words, however many lines they take. */
function stand() {
  const scene = scenes[at];
  if (!scene || scene.dataset.scene === "done") return;
  const { window: fixed } = scene.dataset;
  const under = scene.offsetTop + scene.offsetHeight + Math.max(22, innerHeight * 0.045);
  const down = fixed ? (innerHeight * Number(fixed)) / 100 : Math.max(innerHeight * 0.37, under);
  place.style.translate = `-50% ${Math.round(down)}px`;
}

const progress = () => {
  const box = track.getBoundingClientRect();
  return Math.min(1, Math.max(0, -box.top / Math.max(1, box.height - innerHeight)));
};
const look = () => show(Math.min(scenes.length - 1, Math.floor(progress() * scenes.length)));

/* ------------------------------------------------------- What it tells back */

/** Puts the page in the look that was picked in the window, out of the button
 * that picked it. */
function change(name: string, to: string, from: { x: number; y: number } | null) {
  const put = () => {
    if (name === "accent") {
      // The page's colours for an accent are kept per theme.
      root.dataset.theme = theme();
      root.dataset.accent = to;
    } else if (to !== theme()) find("theme-toggle").click();
    threads.colours();
    if (calm) still();
  };
  if (calm || !document.startViewTransition) return put();
  const box = frame.getBoundingClientRect();
  const x = box.left + (from?.x ?? box.width / 2);
  const y = box.top + (from?.y ?? box.height / 2);
  const far = Math.hypot(Math.max(x, innerWidth - x), Math.max(y, innerHeight - y));
  root.dataset.reveal = "";
  const turn = document.startViewTransition(put);
  void turn.ready
    .then(() =>
      root.animate(
        { clipPath: [`circle(0 at ${x}px ${y}px)`, `circle(${far}px at ${x}px ${y}px)`] },
        { duration: 760, easing: "cubic-bezier(0.22, 1, 0.36, 1)", pseudoElement: "::view-transition-new(root)" },
      ),
    )
    .catch(() => {});
  void turn.finished.finally(() => delete root.dataset.reveal);
}

function remind({ title, time }: Extract<Tells, { kind: "saved" }>["plan"]) {
  const two = (part: number) => String(part).padStart(2, "0");
  const card = new URLSearchParams({
    surface: "reminder",
    theme: theme(),
    accent: accent(),
    title,
    at: time ? `${two(time.hour)}:${two(time.minute)}` : "",
  });
  reminder.src = `/assets/ask/index.html?${card}`;
}

function told(what: Tells) {
  switch (what.kind) {
    case "ready":
      ready = true;
      wantLook();
      want({ kind: "example", text: VOICES[EXAMPLE]!.text, voice: VOICES[EXAMPLE]! });
      at = -1;
      look();
      break;
    case "height":
      frame.style.height = `${what.height}px`;
      break;
    case "touched":
      theirs = true;
      drop();
      hush();
      say(null);
      break;
    case "loud":
      start();
      loud = what.loudness;
      if (scenes[at]?.dataset.scene === "hear" && !theirs) light(what.heard);
      break;
    case "asked":
      if (!what.known) say("This page knows only a few questions. Try one:", true);
      break;
    case "microphone":
      say("This page can’t hear you, so it plays an example.");
      cue(EXAMPLE);
      break;
    case "opened":
      say("In the app, that opens the full page.");
      break;
    case "changed":
      change(what.name, what.to, what.at);
      break;
    case "saved":
      remind(what.plan);
      break;
  }
}

addEventListener("message", ({ origin, source, data }) => {
  if (origin !== location.origin) return;
  const what = (data as { [MARK]?: Tells } | null)?.[MARK];
  if (!what) return;
  if (source === frame.contentWindow) told(what);
  else if (source === reminder.contentWindow) {
    // Not over the window's own word that the plan is saved.
    if (what.kind === "height") setTimeout(() => onlyIf(reminder, "on", true), calm ? 0 : 700);
    if (what.kind === "closed") onlyIf(reminder, "on", false);
  }
});

/* ------------------------------------------------------------- The threads */

const threads = ridgelines(canvas);
let loud = 0;
let voice = 0;
let rise = 0;

/** With motion off the picture is still: threads, or the mountains. */
function still() {
  threads.draw(0, { voice: 0.2, rise: at === scenes.length - 1 ? 1 : 0 });
}

let drawing = 0;
let before = 0;
function draw(now: number) {
  const passed = Math.min(0.05, (now - before) / 1000);
  before = now;
  const up = at === scenes.length - 1 ? 1 : 0;
  rise += (up - rise) * (1 - Math.exp(-passed * 2.1));
  voice += (Math.max(0.16, loud) - voice) * (1 - Math.exp(-passed * 9));
  threads.draw(now / 1000, { voice, rise });
  drawing = requestAnimationFrame(draw);
}

/* ------------------------------------------------------------------- Begin */

track.dataset.live = "";
track.style.height = `${scenes.length * 92 + 100}svh`;
threads.colours();
threads.measure();
look();
frame.style.height = "100px";
frame.src = `/assets/ask/index.html?surface=assistant&theme=${theme()}`;

addEventListener(
  "scroll",
  () => {
    look();
    if (calm) still();
  },
  { passive: true },
);
new ResizeObserver(() => {
  threads.measure();
  stand();
  if (calm) still();
}).observe(canvas);
// The words get their real size when their font arrives.
const sizes = new ResizeObserver(stand);
scenes.forEach((scene) => sizes.observe(scene));
new IntersectionObserver(([entry]) => {
  cancelAnimationFrame(drawing);
  if (calm) still();
  else if (entry?.isIntersecting) drawing = requestAnimationFrame(draw);
}).observe(stage);

const recolour = () => {
  threads.colours();
  if (calm) still();
  wantLook();
};
addEventListener("sajilo:theme", recolour);
matchMedia("(prefers-color-scheme: light)").addEventListener("change", recolour);

for (const button of all("ask", stage)) {
  button.addEventListener("click", () => {
    drop();
    theirs = true;
    ask("otherTheme" in button.dataset ? otherTheme() : (button.dataset.ask ?? ""));
  });
}
for (const button of all("voice", stage)) {
  const name = button.dataset.voice!;
  const sound = voices.get(name)!;
  button.addEventListener("click", () => {
    drop();
    theirs = false;
    light(0);
    cue(name);
    hear(name);
  });
  sound.addEventListener("playing", () => onlyIf(button, "playing", !sound.muted));
  for (const over of ["pause", "ended"]) sound.addEventListener(over, () => onlyIf(button, "playing", false));
}
function otherTheme(): string {
  const { light: toLight = "", dark: toDark = "" } = scenes.find((each) => each.dataset.light)!.dataset;
  return theme() === "light" ? toDark : toLight;
}

further.addEventListener("click", () => {
  const far = track.offsetHeight - innerHeight;
  scrollTo({ top: track.offsetTop + (far * 1.5) / scenes.length, behavior: calm ? "auto" : "smooth" });
});

// A word pressed or a pointer passing plucks the threads.
let last = 0;
stage.addEventListener("pointermove", (event) => {
  if (calm || event.pointerType !== "mouse" || event.timeStamp - last < 90) return;
  last = event.timeStamp;
  threads.pluck(event.clientX, event.clientY - canvas.getBoundingClientRect().top, 0.11);
});

/* The shortcut itself, on its scene. */
if (navigator.userAgent.includes("Mac")) for (const cap of all("alt")) cap.textContent = "Option";
keys.addEventListener("click", () => {
  drop();
  onlyIf(place, "away", true);
  press();
});
const capOf = (event: KeyboardEvent) =>
  all("key", keys).find(({ dataset }) => dataset.key === (event.code === "Space" ? "Space" : event.key));
addEventListener("keydown", (event) => {
  if (scenes[at]?.dataset.scene !== "keys") return;
  const cap = capOf(event);
  if (cap && (event.altKey || event.shiftKey)) onlyIf(cap, "down", true);
  if (event.code !== "Space" || !event.altKey || !event.shiftKey) return;
  event.preventDefault();
  drop();
  ask(scenes[at]?.dataset.says ?? "");
});
addEventListener("keyup", (event) => {
  const cap = capOf(event);
  if (cap) onlyIf(cap, "down", false);
});

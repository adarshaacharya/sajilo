// What moves on /assistant. The scroll picks the scene; the scene says what the
// window is asked and where it stands. The window is the app's own, in a
// frame, and so is the app beside it, which does what the window was asked.
// All of them talk as `apps/showcase/src/ask/page.ts` describes; what one
// tells the shell goes through here to the other.
import type { Tells, Wants } from "../../../showcase/src/ask/page";
import { VOICES } from "../data/assistant-voices";
import { ridgelines } from "./ridgelines";
import { headline, rail, type Headline } from "./strings";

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
const app = find<HTMLIFrameElement>("app-frame");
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

const onlyIf = (el: HTMLElement, name: string, on: boolean) => {
  if (on) el.dataset[name] = "";
  else delete el.dataset[name];
};

/* ------------------------------------------------------------- The window */

const TYPED_MS = 46;

const theme = () =>
  root.dataset.theme ?? (matchMedia("(prefers-color-scheme: light)").matches ? "light" : "dark");
const accent = () => root.dataset.accent ?? "marigold";

let ready = false;
let appReady = false;
/** Set while the reader is using the window: nothing is typed over them. */
let theirs = false;

const want = (what: Wants, from = frame) =>
  from.contentWindow?.postMessage({ [MARK]: what }, location.origin);
const wantLook = () => {
  const look = { kind: "theme", theme: theme() === "light" ? "light" : "dark", accent: accent() } as const;
  want(look);
  want(look, app);
};

/** Every wait of the scene on show; a new scene drops them. */
let waits: ReturnType<typeof setTimeout>[] = [];
const later = (ms: number, then: () => void) => waits.push(setTimeout(then, ms));
const drop = () => {
  waits.forEach(clearTimeout);
  waits = [];
};

/** Until when the window is being typed into; the threads murmur with it. */
let typedUntil = 0;

function ask(text: string, slowly = !calm) {
  onlyIf(place, "away", false);
  say(null);
  typedUntil = slowly ? performance.now() + text.length * TYPED_MS : 0;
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

/** What Sajilo answers aloud. One player for all of it: the press that asked
 * for it lets this one play. */
const answer = new Audio();
let answerLoudness: number[] = [];
/** The button that was pressed to hear it. */
let pressedToHear: HTMLElement | undefined;

/** How loud the answer is right now, 0 to 1. */
const answering = () =>
  answer.paused || !answer.duration
    ? 0
    : (answerLoudness[Math.floor((answer.currentTime / answer.duration) * answerLoudness.length)] ?? 0);

function reply({ sound, loudness }: Extract<Tells, { kind: "says" }>) {
  answerLoudness = loudness;
  answer.src = sound;
  if (pressedToHear) onlyIf(pressedToHear, "playing", true);
  void answer.play().catch(replied);
}

/** The window goes on: with what else it has to say, or to rest. */
function replied() {
  if (pressedToHear) onlyIf(pressedToHear, "playing", false);
  want({ kind: "said" });
}
answer.addEventListener("ended", replied);

function silence() {
  answer.pause();
  if (pressedToHear) onlyIf(pressedToHear, "playing", false);
}

/** Gets a recording ready while the press that asked for it still counts:
 * browsers play sound only on a press. */
function cue(name: string) {
  hush();
  silence();
  // The last answer's sound is gone by now.
  answer.removeAttribute("src");
  answer.load();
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

/** Has the window hear a recording, `aloud` when the reader asked for it; then
 * it is also answered aloud. */
function hear(name: string, aloud = false) {
  const { text, ...voice } = VOICES[name]!;
  onlyIf(place, "away", false);
  say(null);
  want({ kind: "hear", text, voice, aloud });
}

/* -------------------------------------------------------------- The scenes */

let at = -1;
/** When the scene on show came up; what is put back then is nobody's asking. */
let began = 0;
const SETTLES_MS = 400;

/** The headline of each scene, as a string to play on; none with motion off. */
const lines = new Map<HTMLElement, Headline>();

const words = (scene: HTMLElement | undefined) => [...(scene?.querySelectorAll<HTMLElement>("h2 > span") ?? [])];

/** The words the window has heard so far, lit in the headline. */
function light(heard: number) {
  const line = lines.get(scenes[at]!);
  words(scenes[at]).forEach((word, i) => {
    if (i < heard && !("heard" in word.dataset)) line?.strike(i, 1.5);
    onlyIf(word, "heard", i < heard);
  });
}

/** One thing the page asks by itself; see `assistant.astro`. */
interface Step {
  ask: string;
  go?: string;
  yes?: boolean;
}
const stepsOf = (scene: HTMLElement): Step[] => JSON.parse(scene.dataset.steps ?? "[]");

const ANSWERED_MS = 3600;
/** A card is read, and what came of its yes is looked at in the app. */
const SAID_YES_MS = 5600;

/** Asks one thing after another, until the reader takes over. */
function play(steps: Step[]) {
  const [next, ...rest] = steps;
  if (!next || theirs) return;
  if (next.go) want({ kind: "go", route: next.go }, app);
  ask(next.ask);
  const typed = calm ? 0 : next.ask.length * TYPED_MS;
  if (next.yes) later(typed + 700, () => want({ kind: "yes" }));
  if (rest.length > 0) later(typed + (next.yes ? SAID_YES_MS : ANSWERED_MS), () => play(rest));
}

function press() {
  const caps = all("key", keys);
  caps.forEach((cap, i) =>
    later(i * 150, () => {
      onlyIf(cap, "down", true);
      ripple(cap, 0.16);
    }),
  );
  later(560, () => {
    ripple(keys, 0.34);
    caps.forEach((cap) => onlyIf(cap, "down", false));
    ask(scenes[at]?.dataset.says ?? "");
  });
}

function begin(scene: HTMLElement) {
  const { scene: kind, says } = scene.dataset;
  const { light: toLight = "", dark: toDark = "" } = scene.dataset;
  if (kind === "open" || kind === "do") {
    // The first question would be over before there is an app to see it in.
    if (!appReady) return later(150, () => begin(scene));
    play(calm ? stepsOf(scene).slice(0, 1) : stepsOf(scene));
  }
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
  else if (kind === "wall") play([{ ask: wall.querySelector("button")?.dataset.ask ?? "" }]);
  else if (kind === "keys") later(calm ? 0 : 900, press);
}

function show(next: number) {
  const scene = scenes[next];
  if (!scene || next === at) return;
  const from = next < at ? -1 : 1;
  const first = at < 0;
  at = next;
  began = performance.now();
  drop();
  hush();
  silence();
  pressedToHear = undefined;
  theirs = false;
  say(null);
  scenes.forEach((each, i) => {
    onlyIf(each, "on", i === next);
    each.inert = i !== next;
  });
  // The first one is there before the script is.
  if (!first) lines.get(scene)?.arrive(from);
  beads.show(next, from);
  const kind = scene.dataset.scene;
  onlyIf(wall, "on", kind === "wall");
  wall.inert = kind !== "wall";
  onlyIf(note, "off", kind === "done");
  onlyIf(further, "on", kind === "open");
  onlyIf(reminder, "on", false);
  onlyIf(place, "away", !ready || kind === "keys" || kind === "done");
  place.inert = kind === "done";
  const working = "app" in scene.dataset;
  onlyIf(app, "away", !appReady || !working);
  app.inert = !working;
  for (const chip of all("other-theme", scene)) chip.textContent = otherTheme();
  onlyIf(canvas, "dim", kind === "wall");
  stand();
  if (!ready) return;
  want({ kind: "empty" });
  want({ kind: "afresh" });
  want({ kind: "go", route: "/" }, app);
  // Not for scenes that are only passed on the way.
  later(calm ? 0 : 420, () => begin(scene));
}

const APP = { width: 380, height: 560 };
/** The smallest the app is still an app at, not a stamp. */
const LEAST = 0.58;
const BETWEEN = 28;
/** As tall as the window is with nothing asked, and a little air. */
const BAR = 88;
/** Kept free under the app, for the line at the bottom: two on a phone. */
const UNDER = innerWidth < 640 ? 76 : 58;

/** Puts the window under the scene's words, however many lines they take, and
 * the app beside it; under it where there is no room beside. */
function stand() {
  const scene = scenes[at];
  if (!scene || scene.dataset.scene === "done") return;
  const { window: fixed } = scene.dataset;
  const working = "app" in scene.dataset;
  const under = scene.offsetTop + scene.offsetHeight + Math.max(22, innerHeight * 0.045);
  const down = fixed
    ? (innerHeight * Number(fixed)) / 100
    : Math.max(working ? 0 : innerHeight * 0.37, under);
  const width = place.offsetWidth;
  const beside = innerWidth >= width + BETWEEN + APP.width + 40;
  const top = beside ? down : down + BAR;
  const fits = (innerHeight - top - UNDER) / APP.height;
  const size = Math.min(1, Math.max(LEAST, fits));
  const both = width + BETWEEN + APP.width * size;
  const left = beside ? (innerWidth - both) / 2 : (innerWidth - APP.width * size) / 2;
  const aside = working && beside ? left + width / 2 - innerWidth / 2 : 0;
  place.style.translate = `calc(-50% + ${Math.round(aside)}px) ${Math.round(down)}px`;
  app.style.translate = `${Math.round(beside ? left + width + BETWEEN : left)}px ${Math.round(top)}px`;
  app.style.scale = String(size);
}

const progress = () => {
  const box = track.getBoundingClientRect();
  return Math.min(1, Math.max(0, -box.top / Math.max(1, box.height - innerHeight)));
};
const look = () => show(Math.min(scenes.length - 1, Math.floor(progress() * scenes.length)));

/* ------------------------------------------------------- What it tells back */

/** Puts the page in the look that was picked in the window, out of the button
 * that picked it. */
function change(name: string, to: string, from: { x: number; y: number } | null, within: HTMLElement) {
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
  const box = within.getBoundingClientRect();
  const drawn = box.width / within.offsetWidth;
  const x = box.left + (from ? from.x * drawn : box.width / 2);
  const y = box.top + (from ? from.y * drawn : box.height / 2);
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

const lookOf = (surface: string) =>
  new URLSearchParams({ surface, theme: theme(), accent: accent() });

function remind({ title, time }: Extract<Tells, { kind: "saved" }>["plan"]) {
  const two = (part: number) => String(part).padStart(2, "0");
  const card = lookOf("reminder");
  card.set("title", title);
  card.set("at", time ? `${two(time.hour)}:${two(time.minute)}` : "");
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
      // After what is seen first: it is ten times the window.
      app.src = `/assets/ask/index.html?${lookOf("app")}`;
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
      for (const button of all("playing", stage)) button.style.setProperty("--loud", String(loud));
      if (scenes[at]?.dataset.scene === "hear" && !theirs) light(what.heard);
      break;
    case "says":
      reply(what);
      break;
    case "hushed":
      silence();
      break;
    case "asked":
      if (!what.known) say("This page knows only a few questions. Try one:", true);
      break;
    case "microphone":
      say("This page can’t hear you, so it plays an example.");
      pressedToHear = undefined;
      cue(EXAMPLE);
      break;
    case "opened":
      if (!("app" in (scenes[at]?.dataset ?? {}))) say("In the app, that opens the full page.");
      break;
    case "shell":
      want(what, app);
      if (DOES.test(what.name)) lightUp();
      break;
    case "changed":
      change(what.name, what.to, what.at, frame);
      break;
    case "saved":
      // Beside the app the plan is seen to be saved, and its reminder would
      // stand in front of that.
      if (!("app" in (scenes[at]?.dataset ?? {}))) remind(what.plan);
      break;
  }
}

/** What of the shell's events means that the app does something to see. */
const DOES = /(navigate|settings-changed|plans-changed|notes-changed|radio-order)$/;

/** The app's edge glows as it does what was asked beside it. */
function lightUp() {
  if ("away" in app.dataset || performance.now() - began < SETTLES_MS) return;
  ripple(place, 0.3);
  setTimeout(() => ripple(app, 0.3), 160);
  const gold = getComputedStyle(root).getPropertyValue("--gilt");
  app.animate(
    [
      { outline: `2px solid ${gold}`, outlineOffset: "0px" },
      { outline: "2px solid transparent", outlineOffset: calm ? "0px" : "9px" },
    ],
    { duration: 1100, easing: "ease-out" },
  );
}

/** What the app itself says. */
function appTold(what: Tells) {
  if (what.kind === "ready") {
    appReady = true;
    wantLook();
    onlyIf(app, "away", !("app" in (scenes[at]?.dataset ?? {})));
  } else if (what.kind === "touched") {
    theirs = true;
    drop();
    hush();
  } else if (what.kind === "shell") want(what);
  else if (what.kind === "changed" && what.to !== "system") change(what.name, what.to, what.at, app);
}

addEventListener("message", ({ origin, source, data }) => {
  if (origin !== location.origin) return;
  const what = (data as { [MARK]?: Tells } | null)?.[MARK];
  if (!what) return;
  if (source === frame.contentWindow) told(what);
  else if (source === app.contentWindow) appTold(what);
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
/** Where the pointer is, from -1 to 1 each way; the sun goes after it. */
const pointer = { x: 0, y: 0 };
const pull = { x: 0, y: 0 };

/** Sends a wave through the threads from under something on the page. */
function ripple(from: HTMLElement, power: number) {
  if (calm) return;
  const { left, width, bottom } = from.getBoundingClientRect();
  const horizon = innerHeight * 0.66;
  threads.pluck(left + width / 2, Math.max(horizon, bottom) - canvas.getBoundingClientRect().top, power);
}

/** With motion off the picture is still: threads, or the mountains. */
function still() {
  threads.draw(0, { voice: 0.2, rise: at === scenes.length - 1 ? 1 : 0 });
}

/* The questions on the wall are blown along by the scroll. */
const gusts = all("gust", wall);
let scrolled = scrollY;
let wind = 1;
function blow(passed: number) {
  const fast = Math.min(7, 1 + Math.abs(scrollY - scrolled) / Math.max(passed, 0.001) / 420);
  scrolled = scrollY;
  if (scenes[at]?.dataset.scene !== "wall") return;
  const was = wind;
  wind += (fast - wind) * (1 - Math.exp(-passed * (fast > wind ? 8 : 1.6)));
  if (Math.abs(wind - was) < 0.002) return;
  for (const gust of gusts) for (const drift of gust.getAnimations()) drift.playbackRate = wind;
}

let drawing = 0;
let before = 0;
function draw(now: number) {
  const passed = Math.min(0.05, (now - before) / 1000);
  before = now;
  const up = at === scenes.length - 1 ? 1 : 0;
  rise += (up - rise) * (1 - Math.exp(-passed * 2.1));
  const typing = now < typedUntil ? 0.3 + 0.14 * Math.sin(now / TYPED_MS) : 0;
  const said = answering();
  if (said > 0) pressedToHear?.style.setProperty("--loud", String(said));
  voice += (Math.max(0.16, loud, said, typing) - voice) * (1 - Math.exp(-passed * 9));
  pull.x += (pointer.x - pull.x) * (1 - Math.exp(-passed * 2.6));
  pull.y += (pointer.y - pull.y) * (1 - Math.exp(-passed * 2.6));
  threads.draw(now / 1000, { voice, rise, pull });
  blow(passed);
  drawing = requestAnimationFrame(draw);
}

/* ------------------------------------------------------------------- Begin */

/** To the middle of a scene's stretch of the scroll. */
function goTo(scene: number) {
  const far = track.offsetHeight - innerHeight;
  scrollTo({ top: track.offsetTop + (far * (scene + 0.5)) / scenes.length, behavior: calm ? "auto" : "smooth" });
}

const railBox = find("rail");
scenes.forEach((scene, i) => {
  const bead = find<HTMLTemplateElement>("bead-shape").content.firstElementChild!.cloneNode(true) as HTMLElement;
  const name = scene.querySelector("h1 > :last-child, h2")!.textContent.replace(/\s+/g, " ").trim();
  const shown = bead.querySelector<HTMLElement>("[data-bead-name]")!;
  shown.textContent = name;
  if (/[\u0900-\u097f]/.test(name)) shown.lang = "ne";
  bead.addEventListener("click", () => goTo(i));
  railBox.append(bead);
});
const beads = rail(railBox, calm);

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

const FLIES_MS = 460;
/** Carries a question from where it was pressed into the window. Returns how
 * long that takes. */
function fly(from: HTMLElement, text: string): number {
  if (calm || "away" in place.dataset) return 0;
  const start = from.getBoundingClientRect();
  const end = place.getBoundingClientRect();
  const words = document.createElement("span");
  const { fontSize } = getComputedStyle(from);
  words.className = "pointer-events-none fixed top-0 left-0 z-50 origin-left whitespace-nowrap font-medium text-gilt";
  words.style.fontSize = fontSize;
  words.ariaHidden = "true";
  words.textContent = text;
  document.body.append(words);
  const { width, height } = words.getBoundingClientRect();
  const x = start.left + (start.width - width) / 2;
  const y = start.top + (start.height - height) / 2;
  const toX = end.left + 18;
  const toY = end.top + 30 - height / 2;
  const size = 16 / parseFloat(fontSize);
  const up = Math.min(y, toY) - 26;
  words.animate(
    [
      { transform: `translate(${x}px, ${y}px)`, easing: "cubic-bezier(0.3, 0, 0.6, 1)" },
      { transform: `translate(${(x + toX) / 2}px, ${up}px) scale(${(1 + size) / 2})`, offset: 0.45, easing: "cubic-bezier(0.3, 0, 0.3, 1)" },
      { transform: `translate(${toX}px, ${toY}px) scale(${size})`, opacity: 1, offset: 0.92 },
      { transform: `translate(${toX}px, ${toY}px) scale(${size})`, opacity: 0 },
    ],
    { duration: FLIES_MS, fill: "forwards" },
  ).onfinish = () => {
    words.remove();
    ripple(place, 0.2);
    place.animate([{ scale: 1 }, { scale: 1.015 }, { scale: 1 }], { duration: 260, easing: "ease-out" });
  };
  return FLIES_MS - 40;
}

for (const button of all("ask", stage)) {
  button.addEventListener("click", () => {
    drop();
    theirs = true;
    const { go } = button.dataset;
    if (go) want({ kind: "go", route: go }, app);
    const text = "otherTheme" in button.dataset ? otherTheme() : (button.dataset.ask ?? "");
    later(fly(button, text), () => ask(text));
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
    pressedToHear = button;
    hear(name, true);
  });
  sound.addEventListener("playing", () => onlyIf(button, "playing", !sound.muted));
  for (const over of ["pause", "ended"]) sound.addEventListener(over, () => onlyIf(button, "playing", false));
}
function otherTheme(): string {
  const { light: toLight = "", dark: toDark = "" } = scenes.find((each) => each.dataset.light)!.dataset;
  return theme() === "light" ? toDark : toLight;
}

further.addEventListener("click", () => goTo(1));

// A pointer passing plucks the threads; pressed down, it strums them.
let last = 0;
const touch = ({ clientX, clientY }: PointerEvent, power: number) =>
  threads.pluck(clientX, clientY - canvas.getBoundingClientRect().top, power);
if (!calm) {
  stage.addEventListener("pointermove", (event) => {
    pointer.x = (event.clientX / innerWidth) * 2 - 1;
    pointer.y = (event.clientY / innerHeight) * 2 - 1;
    if (event.timeStamp - last < 90) return;
    last = event.timeStamp;
    touch(event, event.buttons > 0 ? 0.26 : 0.11);
  });
  stage.addEventListener("pointerdown", (event) => {
    // From above them, or from a mountain, a full one would run into the words.
    touch(event, event.clientY > innerHeight * 0.6 && rise < 0.5 ? 0.38 : 0.2);
    lines.get(scenes[at]!)?.pluck(event.clientX, event.clientY, 3.4);
  });
  // Letters are measured one by one, so their font has to be there.
  const font = Promise.all([document.fonts.load("700 100px Geist"), document.fonts.ready]);
  void Promise.race([font, new Promise((done) => setTimeout(done, 2000))]).then(() => {
    for (const scene of scenes) {
      const line = scene.querySelector<HTMLElement>("[data-string], h2");
      if (line) lines.set(scene, headline(line));
    }
    all("string").filter((line) => !stage.contains(line)).forEach(headline);
  });
}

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
  if (cap && !event.repeat && (event.altKey || event.shiftKey)) {
    onlyIf(cap, "down", true);
    ripple(cap, 0.2);
  }
  if (event.code !== "Space" || !event.altKey || !event.shiftKey) return;
  event.preventDefault();
  drop();
  ask(scenes[at]?.dataset.says ?? "");
});
addEventListener("keyup", (event) => {
  const cap = capOf(event);
  if (cap) onlyIf(cap, "down", false);
});

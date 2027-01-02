// What makes /assistant answer a touch: a row of things tied together like
// points on a string. One that is lifted or struck pulls its neighbours along,
// and the row rings until it is still. The headlines' letters and the beads
// beside the page are both such rows.

export interface Row {
  /** Where each thing is pulled to while something holds it. */
  hold(to: (i: number) => number): void;
  /** Strikes the row; `power` is the speed each thing gets. */
  strike(power: (i: number) => number): void;
}

/** How hard a thing is pulled home, how soon it stops, and how hard its
 * neighbours pull. */
const HOME = 170;
const STOPS = 9;
const TIED = 250;
const STEP = 1 / 125;

/** `tied(i)` is whether thing `i` hangs together with the one before it. The
 * row asks for frames only while it moves. */
export function row(count: number, tied: (i: number) => boolean, paint: (at: Float32Array) => void): Row {
  const at = new Float32Array(count);
  const speed = new Float32Array(count);
  const held = new Float32Array(count);
  let frame = 0;
  let before = 0;
  let owed = 0;

  function step() {
    const pull = at.map((here, i) => {
      let force = (held[i]! - here) * HOME - speed[i]! * STOPS;
      if (i > 0 && tied(i)) force += (at[i - 1]! - here) * TIED;
      if (i < count - 1 && tied(i + 1)) force += (at[i + 1]! - here) * TIED;
      return force;
    });
    for (let i = 0; i < count; i++) {
      speed[i]! += pull[i]! * STEP;
      at[i]! += speed[i]! * STEP;
    }
  }

  function move(now: number) {
    owed = Math.min(0.05, owed + (now - before) / 1000);
    before = now;
    for (; owed >= STEP; owed -= STEP) step();
    const moving = at.some((here, i) => Math.abs(speed[i]!) > 0.004 || Math.abs(held[i]! - here) > 0.0008);
    // A lifted neighbour keeps a held row from ever reaching what holds it.
    const resting = !moving && held.every((to) => to === 0);
    if (resting) at.fill(0);
    paint(at);
    const still = speed.every((each) => Math.abs(each) < 0.0005);
    frame = resting || still ? 0 : requestAnimationFrame(move);
  }
  function wake() {
    if (frame) return;
    before = performance.now();
    owed = STEP;
    frame = requestAnimationFrame(move);
  }

  return {
    hold(to) {
      let changed = false;
      for (let i = 0; i < count; i++) {
        const next = to(i);
        if (next === held[i]) continue;
        held[i] = next;
        changed = true;
      }
      if (changed) wake();
    },
    strike(power) {
      for (let i = 0; i < count; i++) speed[i]! += power(i);
      wake();
    },
  };
}

/* ---------------------------------------------------------- The headlines */

export interface Headline {
  /** The letters come in one after another, from below or from above. */
  arrive(from: 1 | -1): void;
  /** Strikes the letters around a place on the screen. */
  pluck(x: number, y: number, power: number): void;
  /** Strikes one letter or word. */
  strike(i: number, power: number): void;
}

const pen = document.createElement("canvas").getContext("2d")!;
/** What the font takes out between two letters, in em. Letters that stand
 * alone to be moved lose it, and it shows in a word as large as these. */
function kerning(pair: string, font: string): number {
  pen.font = font;
  const [first, second] = [...pair];
  return (pen.measureText(pair).width - pen.measureText(first!).width - pen.measureText(second!).width) / 100;
}

/** Puts every letter in a box of its own. Screen readers get the line whole. */
function split(line: HTMLElement): HTMLElement[] {
  const { fontWeight, fontFamily } = getComputedStyle(line);
  const font = `${fontWeight} 100px ${fontFamily}`;
  const letters: HTMLElement[] = [];
  const shown = document.createElement("span");
  shown.ariaHidden = "true";
  shown.className = "select-none";
  for (const node of line.childNodes) {
    if (node.nodeType !== Node.TEXT_NODE) {
      shown.append(node.cloneNode(true));
      continue;
    }
    for (const part of (node.textContent ?? "").split(/(\s+)/)) {
      if (!part.trim()) {
        shown.append(part && " ");
        continue;
      }
      const word = document.createElement("span");
      word.className = "inline-block whitespace-nowrap";
      [...part].forEach((letter, i, all) => {
        const box = document.createElement("span");
        box.className = "inline-block";
        box.textContent = letter;
        if (i > 0) box.style.marginLeft = `${kerning(all[i - 1]! + letter, font).toFixed(4)}em`;
        word.append(box);
        letters.push(box);
      });
      shown.append(word);
    }
  }
  const read = document.createElement("span");
  read.className = "sr-only";
  read.textContent = line.innerText.replace(/\s+/g, " ").trim();
  line.replaceChildren(read, shown);
  return letters;
}

/** How far a letter under the pointer is lifted, and how wide the pointer
 * reaches, in the line's own em. */
const LIFT = 0.3;
const REACH = 0.62;

/** Makes a string of a headline: of its letters, or, where it is already in
 * spans (Nepali, whose letters hang together), of its words. */
export function headline(line: HTMLElement): Headline {
  const spans = [...line.querySelectorAll<HTMLElement>(":scope > span")];
  const parts = spans.length > 0 ? spans : split(line);
  let em = 1;
  let places: { x: number; y: number; half: number }[] = [];
  const measure = () => {
    em = parseFloat(getComputedStyle(line).fontSize) || 1;
    const home = line.getBoundingClientRect();
    places = parts.map((part) => {
      const { left, top, width, height } = part.getBoundingClientRect();
      return { x: left + width / 2 - home.left, y: top + height / 2 - home.top, half: width / 2 };
    });
  };
  measure();
  new ResizeObserver(measure).observe(line);

  const letters = row(
    parts.length,
    (i) => Math.abs(places[i]!.y - places[i - 1]!.y) < em * 0.5,
    (at) =>
      parts.forEach((part, i) => {
        const turn = ((at[i + 1] ?? at[i]!) - (at[i - 1] ?? at[i]!)) * 34;
        part.style.transform = at[i] === 0 ? "" : `translateY(${at[i]!.toFixed(4)}em) rotate(${turn.toFixed(2)}deg)`;
      }),
  );
  /** From 1 at the pointer to 0 out of its reach. */
  const near = (i: number, x: number, y: number) => {
    const place = places[i]!;
    if (Math.abs(place.y - y) > em * 0.62) return 0;
    const away = Math.max(0, Math.abs(place.x - x) - place.half * 0.6) / (em * REACH);
    return away > 1.6 ? 0 : Math.exp(-away * away * 2);
  };

  const scene = line.closest<HTMLElement>("[data-scene]");
  let held = false;
  const release = () => {
    if (!held) return;
    held = false;
    letters.hold(() => 0);
  };
  addEventListener(
    "pointermove",
    (event) => {
      // The scenes lie on top of one another; only the one on show is touched.
      if (scene && !("on" in scene.dataset)) return release();
      const home = line.getBoundingClientRect();
      const x = event.clientX - home.left;
      const y = event.clientY - home.top;
      if (y < -em * 0.2 || y > home.height + em * 0.2) return release();
      held = true;
      letters.hold((i) => -LIFT * near(i, x, y));
    },
    { passive: true },
  );
  for (const over of ["pointerup", "pointercancel"]) {
    addEventListener(over, (event) => (event as PointerEvent).pointerType !== "mouse" && release());
  }
  document.documentElement.addEventListener("pointerleave", release);

  return {
    arrive(from) {
      const each = Math.min(24, 380 / parts.length);
      parts.forEach((part, i) =>
        part.animate([{ opacity: 0, translate: `0 ${from * 0.5}em` }, {}], {
          duration: 640,
          delay: 80 + i * each,
          easing: "cubic-bezier(0.22, 1, 0.36, 1)",
          fill: "backwards",
        }),
      );
    },
    pluck(x, y, power) {
      const home = line.getBoundingClientRect();
      letters.strike((i) => -power * near(i, x - home.left, y - home.top));
    },
    strike: (i, power) => letters.strike((each) => (each === i ? -power : 0)),
  };
}

/* ------------------------------------------------- The string of the scenes */

const APART = 28;
/** How far the pointer bends it, in pixels. */
const BEND = 20;

/** The string beside the page, with a bead for each scene. */
export function rail(box: HTMLElement, calm: boolean) {
  const beads = [...box.querySelectorAll<HTMLElement>("[data-bead]")];
  const thread = box.querySelector("path")!;
  const middle = 22;
  const paint = (at: ArrayLike<number>) => {
    const points = beads.map((_, i) => [middle + at[i]!, (i + 0.5) * APART] as const);
    let line = `M${middle} 0`;
    points.forEach(([x, y], i) => {
      const [nextX, nextY] = points[i + 1] ?? [middle, beads.length * APART];
      line += ` Q${x.toFixed(2)} ${y} ${((x + nextX) / 2).toFixed(2)} ${(y + nextY) / 2}`;
    });
    thread.setAttribute("d", `${line} L${middle} ${beads.length * APART}`);
    beads.forEach((bead, i) => (bead.style.transform = `translateX(${at[i]!.toFixed(2)}px)`));
  };
  paint(new Float32Array(beads.length));
  const string = row(beads.length, () => true, paint);

  if (!calm) {
    box.addEventListener("pointermove", ({ clientX, clientY }) => {
      const home = box.getBoundingClientRect();
      const x = clientX - home.left - middle;
      const y = clientY - home.top;
      const to = Math.max(-BEND, Math.min(BEND, x));
      string.hold((i) => to * Math.exp(-((((i + 0.5) * APART - y) / (APART * 1.1)) ** 2)));
    });
    box.addEventListener("pointerleave", () => string.hold(() => 0));
  }
  return {
    show(at: number, from: 1 | -1) {
      beads.forEach((bead, i) => {
        if (i === at) bead.setAttribute("aria-current", "true");
        else bead.removeAttribute("aria-current");
      });
      if (!calm) string.strike((i) => (i === at ? 190 * from : 0));
    },
  };
}

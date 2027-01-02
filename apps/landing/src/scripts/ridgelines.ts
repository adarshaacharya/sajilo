// The picture on /assistant: rows of gold thread that move like a voice, and
// rise into the Himalaya. Drawn on a canvas, back row first, each row hiding
// what is behind it.

/** A bump travelling out from where someone touched the threads. */
interface Pluck {
  x: number;
  z: number;
  born: number;
  power: number;
}

/** What the page asks of the picture. Every value runs from 0 to 1. */
export interface Scene {
  /** How loud the voice is. */
  voice: number;
  /** How far the threads have become mountains. */
  rise: number;
  /** Where the sun is pulled to, from -1 to 1 across and down. */
  pull?: { x: number; y: number };
}

/** Each peak: across, back to front, height, half its width. Across is
 * measured in picture widths from the middle, so a phone sees the middle. */
const PEAKS = [
  [-0.02, 0.2, 1, 0.21],
  [0.13, 0.12, 0.7, 0.17],
  [-0.2, 0.14, 0.78, 0.19],
  [-0.36, 0.26, 0.62, 0.17],
  [0.3, 0.24, 0.9, 0.2],
  [0.45, 0.16, 0.66, 0.18],
  [-0.5, 0.12, 0.72, 0.18],
  [0.05, 0.46, 0.34, 0.2],
  [-0.26, 0.52, 0.32, 0.22],
  [0.36, 0.56, 0.3, 0.22],
] as const;

const PLUCK_LIFE = 1.7;

function hash(x: number, y: number): number {
  const n = Math.sin(x * 127.1 + y * 311.7) * 43758.5453;
  return n - Math.floor(n);
}

/** Smooth noise over a plane, 0 to 1. */
function noise(x: number, y: number): number {
  const left = Math.floor(x);
  const top = Math.floor(y);
  const u = (x - left) ** 2 * (3 - 2 * (x - left));
  const v = (y - top) ** 2 * (3 - 2 * (y - top));
  const upper = hash(left, top) * (1 - u) + hash(left + 1, top) * u;
  const lower = hash(left, top + 1) * (1 - u) + hash(left + 1, top + 1) * u;
  return upper * (1 - v) + lower * v;
}

function mountain(x: number, z: number): number {
  let height = 0;
  for (const [peakX, peakZ, top, half] of PEAKS) {
    const away = Math.hypot((x - peakX) / half, (z - peakZ) / 0.3);
    if (away < 1) height = Math.max(height, top * (1 - away) ** 1.12);
  }
  const rock = (noise(x * 30, z * 9) - 0.5) * 0.3 + (noise(x * 84, z * 22) - 0.5) * 0.12;
  return Math.max(0, height + rock * (0.12 + height * 0.8)) + 0.012 * noise(x * 60, z * 40);
}

function voice(x: number, row: number, time: number, level: number): number {
  const middle = Math.max(0, 1 - (x / 0.34) ** 2) ** 2;
  const sound = noise(x * 34 + time * 0.8, row * 3.7 + time * 0.5) * noise(x * 13 - time * 0.5, row * 1.9 + 40);
  return middle * sound * (0.16 + level * 0.95) + 0.02 * noise(x * 46 + time * 0.3, row * 7.1);
}

export function ridgelines(canvas: HTMLCanvasElement) {
  const pen = canvas.getContext("2d")!;
  const plucks: Pluck[] = [];
  let width = 0;
  let height = 0;
  let unit = 1;
  let heights: Float32Array[] = [];
  let ground = "";
  let bright = "";
  let dim = "";
  let sun = "";

  const rows = () => (width < 700 ? 30 : 38);
  /** Where a row's foot is: packed at the horizon, wider apart near the front. */
  const foot = (z: number) => height * (0.6 + 0.44 * z ** 1.35);

  function colours() {
    const style = getComputedStyle(canvas);
    ground = style.getPropertyValue("--ink").trim();
    bright = style.getPropertyValue("--thread").trim();
    dim = style.getPropertyValue("--thread-dim").trim();
    sun = style.getPropertyValue("--thread-sun").trim();
  }

  function measure() {
    const scale = Math.min(2, devicePixelRatio || 1);
    width = canvas.clientWidth;
    height = canvas.clientHeight;
    unit = Math.max(width, 860);
    canvas.width = Math.round(width * scale);
    canvas.height = Math.round(height * scale);
    pen.setTransform(scale, 0, 0, scale, 0, 0);
    // The mountains never change shape, so they are worked out once a size.
    const points = Math.ceil(width / 4) + 1;
    heights = Array.from({ length: rows() }, (_, i) =>
      Float32Array.from({ length: points }, (_, k) => mountain((k * 4 - width / 2) / unit, i / (rows() - 1))),
    );
  }

  function draw(time: number, { voice: level, rise, pull }: Scene) {
    pen.fillStyle = ground;
    pen.fillRect(0, 0, width, height);
    while (plucks[0] && time - plucks[0].born > PLUCK_LIFE) plucks.shift();

    const tall = height * 0.36;
    if (rise > 0) {
      const size = Math.min(width * 0.28, height * 0.2);
      pen.globalAlpha = Math.min(1, rise * 1.6);
      pen.fillStyle = sun;
      pen.beginPath();
      pen.arc(
        width * (0.62 + 0.24 * (pull?.x ?? 0)),
        height * (0.74 - 0.27 * rise + 0.06 * (pull?.y ?? 0)),
        size,
        0,
        Math.PI * 2,
      );
      pen.fill();
      pen.globalAlpha = 1;
    }

    const light = pen.createLinearGradient(0, -tall * 0.62, 0, 0);
    light.addColorStop(0, bright);
    light.addColorStop(0.75, bright);
    light.addColorStop(1, dim);
    pen.lineJoin = "round";
    const count = heights.length;
    for (let i = 0; i < count; i++) {
      const z = i / (count - 1);
      const still = heights[i]!;
      // The back of the range comes up first.
      const up = Math.min(1, Math.max(0, rise * 1.5 - z * 0.5));
      const risen = up * up * (3 - 2 * up);
      pen.save();
      pen.translate(0, foot(z));
      const thread = new Path2D();
      for (let k = 0; k < still.length; k++) {
        const x = (k * 4 - width / 2) / unit;
        let y = still[k]! * risen;
        if (risen < 1) y += voice(x, i, time, level) * (0.5 + 0.6 * z) * (1 - risen);
        for (const pluck of plucks) {
          const age = time - pluck.born;
          const out = Math.hypot(x - pluck.x, (z - pluck.z) * 0.5);
          const edge = (out - age * 0.3) / 0.06;
          if (edge > -1 && edge < 1) y += pluck.power * (1 - edge * edge) ** 2 * (1 - age / PLUCK_LIFE) ** 2;
        }
        thread.lineTo(k * 4, -y * tall);
      }
      const below = new Path2D(thread);
      below.lineTo(width + 8, height);
      below.lineTo(-8, height);
      pen.fillStyle = ground;
      pen.fill(below);
      pen.strokeStyle = light;
      pen.lineWidth = 1 + z * 0.7;
      pen.stroke(thread);
      pen.restore();
    }
  }

  /** Touch the threads at a place on the canvas. */
  function pluck(x: number, y: number, power: number) {
    const depth = Math.min(1, Math.max(0, (y / height - 0.6) / 0.44)) ** (1 / 1.35);
    plucks.push({ x: (x - width / 2) / unit, z: depth, born: performance.now() / 1000, power });
    if (plucks.length > 16) plucks.shift();
  }

  return { colours, measure, draw, pluck };
}

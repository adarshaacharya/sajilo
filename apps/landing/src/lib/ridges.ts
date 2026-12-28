// The Himalaya on the home page's desktop, drawn as paths when the site is
// built: a snow range with one lit face to each peak, and hills in front of it.
// Seeded, so every build draws the same mountains.

export const RIDGE_WIDTH = 1600;
export const RIDGE_HEIGHT = 900;

export type Point = [x: number, y: number];

/** A small seeded generator (mulberry32). */
function random(seed: number): () => number {
  let state = seed;
  return () => {
    state = (state + 0x6d2b79f5) | 0;
    let t = Math.imul(state ^ (state >>> 15), 1 | state);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Breaks the straight run between two points into a rougher one. */
function roughen(from: Point, to: Point, rough: number, depth: number, next: () => number): Point[] {
  if (depth === 0) return [to];
  const middle: Point = [
    (from[0] + to[0]) / 2 + (next() - 0.5) * rough * 0.5,
    (from[1] + to[1]) / 2 + (next() - 0.5) * rough,
  ];
  return [
    ...roughen(from, middle, rough * 0.52, depth - 1, next),
    ...roughen(middle, to, rough * 0.52, depth - 1, next),
  ];
}

const path = (points: Point[]) =>
  `M${points.map(([x, y]) => `${x.toFixed(1)} ${y.toFixed(1)}`).join("L")}Z`;

function line(points: Point[], rough: number, depth: number, next: () => number): Point[] {
  const first = points[0]!;
  return points.slice(1).reduce<Point[]>(
    (drawn, to, i) => drawn.concat(roughen(points[i]!, to, rough, depth, next)),
    [first],
  );
}

const closed = (points: Point[]) =>
  path([...points, [RIDGE_WIDTH + 60, RIDGE_HEIGHT], [-60, RIDGE_HEIGHT]]);

/** The snow range: valley, peak, valley, peak, … and the lit west face of
 * each peak. */
function snowRange(): { range: string; faces: string } {
  const next = random(8848);
  const turns: Point[] = [
    [-60, 540], [52, 452], [128, 505], [196, 428], [238, 452], [330, 306], [418, 428], [470, 396], [546, 512],
    [612, 424], [700, 520], [842, 430], [960, 535], [1072, 404], [1140, 446], [1206, 352], [1236, 372],
    [1310, 262], [1400, 420], [1452, 386], [1520, 498], [1580, 430], [1660, 530],
  ];
  const range: Point[] = [turns[0]!];
  const faces: string[] = [];
  for (let i = 1; i < turns.length; i++) {
    const drop = Math.abs(turns[i]![1] - turns[i - 1]![1]);
    const side = roughen(turns[i - 1]!, turns[i]!, 14 + drop * 0.2, 4, next);
    // Odd turns are peaks, so this side is the one the light falls on.
    if (i % 2 === 1) {
      const peak = turns[i]!;
      const valley = turns[i - 1]!;
      const height = valley[1] - peak[1];
      // The crease runs down from the summit, a little into the shaded side,
      // and spurs of rock break the snow below it.
      const foot: Point = [peak[0] + height * 0.3, peak[1] + height * 1.7 + 30];
      const crease = roughen(peak, foot, 24 + height * 0.5, 4, next);
      const spur: Point = [(peak[0] + valley[0]) / 2, valley[1] + height * 0.35];
      const base = [
        ...roughen(foot, spur, 40 + height * 0.3, 3, next),
        ...roughen(spur, [valley[0], valley[1] + 6], 24, 3, next),
      ];
      faces.push(path([valley, ...side, ...crease, ...base]));
    }
    range.push(...side);
  }
  return { range: closed(range), faces: faces.join("") };
}

const hills = (seed: number, points: Point[], rough: number) =>
  closed(line(points, rough, 4, random(seed)));

/** The turns of the near hill, which the stupa stands on. */
const NEAR: Point[] = [[-60, 800], [260, 742], [560, 806], [860, 768], [1180, 812], [1440, 752], [1660, 800]];

export const ridges = {
  ...snowRange(),
  far: hills(1, [[-60, 600], [210, 540], [430, 622], [690, 560], [930, 632], [1180, 548], [1400, 618], [1660, 556]], 34),
  middle: hills(2, [[-60, 660], [150, 700], [400, 640], [640, 716], [900, 668], [1130, 720], [1370, 650], [1660, 706]], 26),
  near: hills(3, NEAR, 16),
};

/** The road along the near hill, smooth where the hill's own edge is rough:
 * a curve through the hill's turns, from off one side to off the other. */
export const road = NEAR.slice(1).reduce((drawn, [x, y], i) => {
  const [fromX, fromY] = NEAR[i]!;
  const middle = (fromX + x) / 2;
  return `${drawn}C${middle} ${fromY - 4} ${middle} ${y - 4} ${x} ${y - 4}`;
}, `M${NEAR[0]![0]} ${NEAR[0]![1] - 4}`);

/** Where the stupa stands: its dome's foot, just sunk into the near hill. */
export const STUPA: Point = [1430, 728];

/** Where it stands on the home page's desktop: the rise on the left, which the
 * app hanging from the menu bar leaves in view. */
export const STUPA_LEFT: Point = [292, 722];

/** Where the sun comes up: the gap left of the highest peaks, whose lit faces
 * look towards it. */
export const SUN: Point = [957, 442];

/** The sun's twelve rays, as on the flag of Nepal, around 0,0. */
export const rays = Array.from({ length: 12 }, (_, i) => {
  const at = (turn: number, reach: number) =>
    `${(Math.sin(turn) * reach).toFixed(1)} ${(-Math.cos(turn) * reach).toFixed(1)}`;
  const middle = (i * Math.PI) / 6;
  return `M${at(middle - 0.2, 50)}L${at(middle, 74)}L${at(middle + 0.2, 50)}Z`;
}).join("");

/** Prayer flags strung from the stupa's crown to the hill on either side, in
 * the order they are always hung: blue, white, red, green, yellow. */
export const flags = (() => {
  const strings: string[] = [];
  const cloths: { d: string; colour: number }[] = [];
  const crown: Point = [0, -124];
  for (const [endX, endY, sag] of [[-200, 58, 30], [150, 52, 22]] as const) {
    const control: Point = [endX / 2, (crown[1] + endY) / 2 + sag];
    strings.push(`M${crown.join(" ")}Q${control.join(" ")} ${endX} ${endY}`);
    const at = (t: number): Point => [
      (1 - t) ** 2 * crown[0] + 2 * t * (1 - t) * control[0] + t ** 2 * endX,
      (1 - t) ** 2 * crown[1] + 2 * t * (1 - t) * control[1] + t ** 2 * endY,
    ];
    const count = Math.round(Math.hypot(endX - crown[0], endY - crown[1]) / 17);
    for (let i = 1; i < count; i++) {
      const [x, y] = at((i - 0.36) / count);
      const [toX, toY] = at((i + 0.36) / count);
      const n = (value: number) => value.toFixed(1);
      cloths.push({
        d: `M${n(x)} ${n(y)}L${n(toX)} ${n(toY)}L${n(toX - 1)} ${n(toY + 11)}L${n(x - 1)} ${n(y + 11)}Z`,
        colour: ((i - 1) % 5) + 1,
      });
    }
  }
  return { strings: strings.join(""), cloths };
})();

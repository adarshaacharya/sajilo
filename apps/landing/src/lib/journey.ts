// The way up the home page: six places between the Tarai and the Himalaya, one
// before each part of the page, each lower than the next. Names and heights
// come from the app's own list of places.
import places from "../../../../data/places/nepal.json";

export const SCENE_WIDTH = 1440;
export const SCENE_HEIGHT = 340;

/** How high the road is at `x`. It climbs all the way across, and `back` is the
 * next leg of the zigzag: the same climb, right to left. */
export function roadAt(x: number, back: boolean): number {
  const along = back ? SCENE_WIDTH - x : x;
  return 304 - along * 0.03 + Math.sin(along / 150) * 6;
}

/** Which way the road tilts at `x`, in degrees. */
export const tiltAt = (x: number, back: boolean) =>
  (Math.atan2(roadAt(x + 24, back) - roadAt(x - 24, back), 48) * 180) / Math.PI;

const across = (step: number, y: (x: number) => number) =>
  Array.from({ length: Math.ceil((SCENE_WIDTH + 80) / step) + 1 }, (_, i) => {
    const x = -40 + i * step;
    return `${x} ${y(x).toFixed(1)}`;
  }).join("L");

export const roadLine = (back: boolean) => `M${across(20, (x) => roadAt(x, back))}`;

/** A smooth hill line `rise` high, closed behind the road. */
export function hill(rise: number, turn: number): string {
  const y = (x: number) => 262 - rise * (0.62 + 0.25 * Math.sin(x / 210 + turn) + 0.13 * Math.sin(x / 83 + turn * 2.3));
  return `M${across(16, y)}V${SCENE_HEIGHT - 12}H-40Z`;
}

const stops = {
  janakpur: { back: false, rise: 22, snow: 0, ask: "छठ कहिले हो?", askEn: "When is Chhath?" },
  dharan: { back: true, rise: 70, snow: 0, ask: "आलु कति हो?", askEn: "How much are the potatoes?" },
  ilam: { back: false, rise: 118, snow: 0, ask: "आज पानी पर्छ होला?", askEn: "Think it will rain today?" },
  kathmandu: { back: true, rise: 104, snow: 0, ask: "चिया खान जाऔँ न!", askEn: "Come on, let's go for tea!" },
  charikot: { back: false, rise: 126, snow: 0.55, ask: "बाबु, त्यहाँ कति बज्यो?", askEn: "What time is it there, son?" },
  "namche-bazaar": { back: true, rise: 92, snow: 0.8, ask: "अब त पुगियो, होइन?", askEn: "We're there now, aren't we?" },
} as const;

export type StopId = keyof typeof stops;

export function stopAt(id: StopId) {
  const place = places.find((p) => p.id === id);
  if (!place) throw new Error(`No place called ${id} in data/places`);
  return { ...stops[id], name: place.name, nameNe: place.nameNe, elevation: place.elevation };
}

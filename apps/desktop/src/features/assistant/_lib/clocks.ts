import { minutesFromNepal } from "../../../shared/lib/world-clock";
import type { WorldPlace } from "../../../types/api/WorldPlace";

/** More to pick from than this is a list to read, not a choice. */
const MOST = 5;

/** One place for each time it is there now, larger ones first. Two that have
 * the same time have the same answer. */
export function clocksOf(found: WorldPlace[]): WorldPlace[] {
  const times = new Map<number, WorldPlace>();
  for (const place of found) {
    const time = minutesFromNepal(place.timeZone);
    if (!times.has(time)) times.set(time, place);
  }
  return [...times.values()].slice(0, MOST);
}

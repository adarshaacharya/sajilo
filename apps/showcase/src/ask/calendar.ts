/** The calendar for every day the page may be opened on, from
 * `data/days.json`, which the calendar engine wrote. Nothing here works out a
 * date: it is only looked up. */
import type { NepaliDate } from "../../../desktop/src/types/api/NepaliDate";
import daysUrl from "./data/days.json?url";

export interface Day {
  conversion: {
    nepali: NepaliDate;
    gregorian: string;
    nepaliMonthName: string;
    englishMonthName: string;
    /** 0 is Sunday. */
    weekday: number;
    weeklyHoliday: string | null;
  };
  event: { is_public_holiday: boolean; name: string | null; tithi: string } | null;
  tithi: { en: string; ne: string } | null;
}
export interface From {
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

export const read = <T>(url: string): Promise<T> =>
  fetch(url).then((response) => response.json());
export const calendar = read<Days>(daysUrl);

const KATHMANDU = new Intl.DateTimeFormat("en-CA", { timeZone: "Asia/Kathmandu" });
export const todayIso = () => KATHMANDU.format(new Date());
const DAY_MS = 86_400_000;
export const daysFrom = (from: string, to: string) =>
  Math.round((Date.parse(to) - Date.parse(from)) / DAY_MS);

export const same = (a: NepaliDate, b: NepaliDate) =>
  a.year === b.year && a.month === b.month && a.day === b.day;

export async function dayOn(iso: string): Promise<Day | undefined> {
  const { days } = await calendar;
  return days.find(({ conversion }) => conversion.gregorian === iso);
}

export async function on(date: NepaliDate): Promise<Day | undefined> {
  const { days } = await calendar;
  return days.find(({ conversion }) => same(conversion.nepali, date));
}

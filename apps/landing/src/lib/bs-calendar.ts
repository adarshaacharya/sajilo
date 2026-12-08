/**
 * Lookup and wording for the calendar pages. Every date, tithi and holiday
 * comes from the recording (`calendarMonths`); nothing here converts between
 * calendars. It only finds months, names their URLs and formats the English
 * dates the recording already carries.
 */
import { calendarMonths, type ArchiveDay, type ArchiveMonth } from "../data/showcase";

export type { ArchiveDay, ArchiveMonth };

/** Years with a real calendar behind them. The oldest bundled year carries
 * almost no tithi or festivals, and a page of bare dates helps nobody. */
const hasData = (months: ArchiveMonth[]) =>
  months.flatMap((m) => m.days).filter((d) => d.tithi).length > 300;

const byYear = new Map<number, ArchiveMonth[]>();
for (const month of calendarMonths) {
  const list = byYear.get(month.year) ?? [];
  list.push(month);
  byYear.set(month.year, list);
}
for (const [year, months] of byYear) if (!hasData(months)) byYear.delete(year);

/** Oldest first. */
export const YEARS = [...byYear.keys()].sort((a, b) => a - b);
export const FIRST_YEAR = YEARS[0];
export const LAST_YEAR = YEARS[YEARS.length - 1];

export const monthsOf = (year: number): ArchiveMonth[] => byYear.get(year) ?? [];

/** Every month with a page, in calendar order. */
export const ALL_MONTHS: ArchiveMonth[] = YEARS.flatMap(monthsOf);

export const slugOf = (m: Pick<ArchiveMonth, "nameEn">) => m.nameEn.toLowerCase();
export const yearHref = (year: number) => `/calendar/${year}`;
export const monthHref = (m: ArchiveMonth) => `/calendar/${m.year}/${slugOf(m)}`;

export function findMonth(year: number, slug: string): ArchiveMonth | undefined {
  return monthsOf(year).find((m) => slugOf(m) === slug);
}

export function neighbours(m: ArchiveMonth): { prev?: ArchiveMonth; next?: ArchiveMonth } {
  const i = ALL_MONTHS.indexOf(m);
  return { prev: ALL_MONTHS[i - 1], next: ALL_MONTHS[i + 1] };
}

/** Other ways people spell each month, for the page copy, so a search for
 * "Baisakh" or "Asoj" finds the page that says "Baishakh" or "Ashwin". */
const SPELLINGS: Record<string, string[]> = {
  baishakh: ["Baisakh", "Baishak"],
  jestha: ["Jeth", "Jeshtha"],
  asar: ["Asadh", "Ashar"],
  shrawan: ["Saun", "Sawan"],
  bhadra: ["Bhadau", "Bhado"],
  ashwin: ["Asoj", "Ashoj"],
  kartik: ["Kattik"],
  mangsir: ["Mangshir", "Marga"],
  poush: ["Push", "Paush"],
  magh: ["Magha"],
  falgun: ["Fagun", "Phagun"],
  chaitra: ["Chait", "Chaita"],
};
export const spellingsOf = (m: ArchiveMonth) => SPELLINGS[slugOf(m)] ?? [];

/** A named public holiday: the source's holiday flag on a day with a
 * festival. The source flags every Saturday as a holiday, so a festival that
 * falls on one (a jatra, a tithi observance) would otherwise be counted as a
 * public holiday too; Saturdays are already off, and are shown as such. */
export const isPublicHoliday = (d: ArchiveDay) =>
  d.holiday && d.events !== null && d.weekly !== "saturday";
export const publicHolidays = (m: ArchiveMonth) => m.days.filter(isPublicHoliday);
/** "1 public holiday", "3 public holidays", "no public holidays". */
export const holidayCount = (n: number) =>
  n === 0 ? "no public holidays" : `${n} public ${n === 1 ? "holiday" : "holidays"}`;
/** The same, to start a line: "No public holidays". */
export const holidayCountLine = (n: number) => holidayCount(n).replace(/^n/, "N");
export const festivalDays = (m: ArchiveMonth) => m.days.filter((d) => d.events);

/** The festivals of one day, one by one. The source joins them with commas. */
export function eventParts(events: string): string[] {
  const parts: string[] = [];
  let depth = 0;
  let current = "";
  for (const ch of events) {
    if (ch === "(") depth++;
    if (ch === ")") depth = Math.max(0, depth - 1);
    if (ch === "," && depth === 0) {
      if (current.trim()) parts.push(current.trim());
      current = "";
    } else current += ch;
  }
  if (current.trim()) parts.push(current.trim());
  return parts;
}

/** The day's first festival, without its bracketed detail, to fit a grid cell. */
export const shortEvent = (events: string) => (eventParts(events)[0] ?? "").replace(/\(.*$/, "").trim();

// ---------- English dates ----------

const date = (iso: string) => new Date(iso + "T00:00:00Z");
const fmt = (iso: string, o: Intl.DateTimeFormatOptions) =>
  date(iso).toLocaleDateString("en-GB", { ...o, timeZone: "UTC" });

export const WEEKDAYS_EN = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
export const WEEKDAYS_SHORT = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
export const WEEKDAYS_NE_SHORT = ["आइत", "सोम", "मङ्गल", "बुध", "बिही", "शुक्र", "शनि"];

/** "14 April 2025". */
export const adLong = (iso: string) => fmt(iso, { day: "numeric", month: "long", year: "numeric" });
/** "Monday, 14 April 2025". */
export const adFull = (iso: string) =>
  fmt(iso, { weekday: "long", day: "numeric", month: "long", year: "numeric" });
/** "14 Apr". */
export const adShort = (iso: string) => fmt(iso, { day: "numeric", month: "short" });
export const adDay = (iso: string) => Number(iso.slice(8, 10));

/** "14 April – 14 May 2025", or with both years when it crosses one. */
export function adRange(fromIso: string, toIso: string): string {
  const sameYear = fromIso.slice(0, 4) === toIso.slice(0, 4);
  const from = sameYear ? fmt(fromIso, { day: "numeric", month: "long" }) : adLong(fromIso);
  return `${from} – ${adLong(toIso)}`;
}

/** "April–May 2025", or "December 2025 – January 2026". */
export function adMonths(fromIso: string, toIso: string): string {
  const m = (iso: string) => fmt(iso, { month: "long" });
  const y = (iso: string) => iso.slice(0, 4);
  if (y(fromIso) !== y(toIso)) return `${m(fromIso)} ${y(fromIso)} – ${m(toIso)} ${y(toIso)}`;
  return `${m(fromIso)}–${m(toIso)} ${y(toIso)}`;
}

/** "Apr–May 2025", for titles. */
export function adMonthsShort(fromIso: string, toIso: string): string {
  const m = (iso: string) => fmt(iso, { month: "short" });
  const y = (iso: string) => iso.slice(0, 4);
  if (y(fromIso) !== y(toIso)) return `${m(fromIso)} ${y(fromIso)}–${m(toIso)} ${y(toIso)}`;
  return `${m(fromIso)}–${m(toIso)} ${y(toIso)}`;
}

export const firstAd = (m: ArchiveMonth) => m.days[0].ad;
export const lastAd = (m: ArchiveMonth) => m.days[m.days.length - 1].ad;

/** The English years a BS year spans: "2025–26". */
export function adYears(year: number): string {
  const months = monthsOf(year);
  const from = firstAd(months[0]).slice(0, 4);
  const to = lastAd(months[months.length - 1]).slice(2, 4);
  return `${from}–${to}`;
}

/** Which months each page's "this month" script can point at: the English
 * dates each month starts and ends on, straight from the recording. */
export const monthSpans = () =>
  ALL_MONTHS.map((m) => ({ href: monthHref(m), from: firstAd(m), to: lastAd(m), year: m.year }));

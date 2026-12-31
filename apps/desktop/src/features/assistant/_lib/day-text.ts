import { clockText } from "../../../shared/lib/clock-format";
import type { Conversion } from "../../../shared/lib/ipc";
import { digits } from "../../../shared/lib/numerals";
import { daysBetween, relativeText } from "../../../shared/lib/relative-day";
import { WEEKDAYS_NE_LONG } from "../../../shared/lib/weekdays";
import type { PlanTime } from "../../../types/api/PlanTime";
import type { SaidDay } from "./spoken";
import type { Words } from "./use-words";

/** A day as `spoken` takes it. */
export function saidDay(day: Conversion, todayIso: string): SaidDay {
  return {
    away: daysBetween(todayIso, day.gregorian),
    weekday: day.weekday,
    month: day.nepaliMonthName,
    day: day.nepali.day,
    year: day.nepali.year,
  };
}

const at = (iso: string) => new Date(`${iso}T00:00:00Z`);

/** "Monday" or "सोमबार". */
export function weekdayText(day: Conversion, { language }: Pick<Words, "language">): string {
  if (language === "ne") return WEEKDAYS_NE_LONG[day.weekday] ?? "";
  return at(day.gregorian).toLocaleDateString("en-GB", { weekday: "long", timeZone: "UTC" });
}

/** "१३ पुस २०८३", as the calendar writes it, or "13 Poush 2083" for a calendar
 * in English digits: never both scripts in one date. */
export function bsText(day: Conversion, { language, dates }: Pick<Words, "language" | "dates">) {
  const inNepali = language === "ne" || dates === "devanagari";
  const month = inNepali ? day.nepaliMonthName : day.englishMonthName;
  return `${digits(day.nepali.day, dates)} ${month} ${digits(day.nepali.year, dates)}`;
}

/** "28 December 2026", as every screen writes a Gregorian date. */
export function adText(day: Conversion): string {
  return at(day.gregorian).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "UTC",
  });
}

/** A day as it is said, in the calendar of the language: "Thursday, 31
 * December" or "बिहीबार, १६ पुस", and "Tomorrow, Monday" when it is near. */
export function dayTitle(day: Conversion, todayIso: string, settings: Words): string {
  const { t, language, numerals } = settings;
  const weekday = weekdayText(day, settings);
  const away = daysBetween(todayIso, day.gregorian);
  if (away === 0 || away === 1) return `${relativeText(away, t, numerals)}, ${weekday}`;
  if (language === "ne") {
    return `${weekday}, ${digits(day.nepali.day, numerals)} ${day.nepaliMonthName}`;
  }
  const date = at(day.gregorian).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
    timeZone: "UTC",
  });
  return `${weekday}, ${date}`;
}

/** The small print under `dayTitle`: the date in the other calendar, and in
 * both where the title only says "Tomorrow". */
export function dayNote(day: Conversion, todayIso: string, settings: Words): string {
  const away = daysBetween(todayIso, day.gregorian);
  const [own, other] =
    settings.language === "ne"
      ? [bsText(day, settings), adText(day)]
      : [adText(day), bsText(day, settings)];
  return away === 0 || away === 1 ? `${own} · ${other}` : other;
}

/** "5:00 in the evening": AM and PM are the slip that is easiest to miss. */
export function timeTitle(time: PlanTime, { t, numerals, clock24 }: Words): string {
  if (clock24) return clockText(time, numerals, true);
  const part =
    time.hour < 4
      ? "assistant.at-night"
      : time.hour < 12
        ? "assistant.in-the-morning"
        : time.hour < 17
          ? "assistant.in-the-afternoon"
          : time.hour < 20
            ? "assistant.in-the-evening"
            : "assistant.at-night";
  const clock = `${digits(time.hour % 12 || 12, numerals)}:${digits(time.minute, numerals, 2)}`;
  return t(part).replace("{time}", clock);
}

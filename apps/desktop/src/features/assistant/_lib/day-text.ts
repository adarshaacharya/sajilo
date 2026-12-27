import type { useSettings } from "../../../shared/context/settings-context";
import type { Conversion } from "../../../shared/lib/ipc";
import { digits } from "../../../shared/lib/numerals";
import { WEEKDAYS_NE_LONG } from "../../calendar/_components/date-summary-panel";

type Settings = ReturnType<typeof useSettings>;

const at = (iso: string) => new Date(`${iso}T00:00:00Z`);

/** "Monday" or "सोमबार". */
export function weekdayText(day: Conversion, { language }: Pick<Settings, "language">): string {
  if (language === "ne") return WEEKDAYS_NE_LONG[day.weekday] ?? "";
  return at(day.gregorian).toLocaleDateString("en-GB", { weekday: "long", timeZone: "UTC" });
}

/** "13 Poush 2083" or "१३ पुस २०८३". */
export function bsText(
  day: Conversion,
  { language, numerals }: Pick<Settings, "language" | "numerals">,
): string {
  const month = language === "en" ? day.englishMonthName : day.nepaliMonthName;
  return `${digits(day.nepali.day, numerals)} ${month} ${digits(day.nepali.year, numerals)}`;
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

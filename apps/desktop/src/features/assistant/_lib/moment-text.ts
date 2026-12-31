import { inDigits } from "../../../shared/lib/numerals";
import type { PlanTime } from "../../../types/api/PlanTime";
import { timeTitle } from "./day-text";
import { clockWords, ENGLISH_MONTHS } from "./spoken";
import type { Words } from "./use-words";

const NEPAL = "Asia/Kathmandu";

const dayOf = (at: Date) => at.toLocaleDateString("en-CA", { timeZone: NEPAL });

const A_DAY_MS = 86_400_000;

/** The day something was true on, as it is said: "आज", "हिजो", "डिसेम्बर 28 मा". */
export function saidOn(iso: string): string {
  const date = dayOf(new Date(iso));
  if (date === dayOf(new Date())) return "आज";
  if (date === dayOf(new Date(Date.now() - A_DAY_MS))) return "हिजो";
  return `${saidDate(date)} मा`;
}

const saidDate = (date: string) => {
  const [, month = 1, day = 1] = date.split("-").map(Number);
  return `${ENGLISH_MONTHS[month - 1]} ${day}`;
};

/** When something was true, in Nepal's time: "2:45 in the afternoon" for
 * today, "28 December" for a day before it, and how that is said. */
export function momentText(iso: string, words: Words): { shown: string; said: string } {
  const at = new Date(iso);
  const date = dayOf(at);
  if (date !== dayOf(new Date())) {
    const said = saidDate(date);
    const shown =
      words.language === "ne"
        ? said
        : at.toLocaleDateString("en-GB", { day: "numeric", month: "long", timeZone: NEPAL });
    return { shown: inDigits(shown, words.numerals), said };
  }
  const [hour = 0, minute = 0] = at
    .toLocaleTimeString("en-GB", { hour: "2-digit", minute: "2-digit", timeZone: NEPAL })
    .split(":")
    .map(Number);
  const time: PlanTime = { hour, minute };
  return { shown: timeTitle(time, words), said: `आज ${clockWords(time)}` };
}

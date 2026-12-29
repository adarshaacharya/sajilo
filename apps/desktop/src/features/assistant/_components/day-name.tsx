import type { NepaliDate } from "../../../types/api/NepaliDate";
import { dayTitle } from "../_lib/day-text";
import { useDays } from "../_lib/use-days";
import { useWords } from "../_lib/use-words";

/** A day by its name on a button: "Today's date", or "Tomorrow, Wednesday". */
export function DayName({ date }: { date: NepaliDate }) {
  const words = useWords();
  const found = useDays([date]);
  const day = found?.days[0];
  if (!found || !day) return "…";
  return day.gregorian === found.todayIso
    ? words.t("assistant.todays-date")
    : dayTitle(day, found.todayIso, words);
}

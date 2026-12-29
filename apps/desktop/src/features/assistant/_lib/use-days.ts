import { useEffect, useState } from "react";
import { api, type Conversion } from "../../../shared/lib/ipc";
import type { NepaliDate } from "../../../types/api/NepaliDate";

interface Days {
  todayIso: string;
  /** In the order asked for. */
  days: Conversion[];
}

/** Both calendars' reading of some days, and today to say how near they are.
 * Null until they are known, or when one isn't in the calendar. */
export function useDays(dates: readonly NepaliDate[]): Days | null {
  const [found, setFound] = useState<Days | null>(null);
  const key = dates.map(({ year, month, day }) => `${year}-${month}-${day}`).join();

  useEffect(() => {
    let live = true;
    if (!key) return setFound(null);
    const asked = key.split(",").map((date) => date.split("-").map(Number));
    Promise.all([
      api.today(),
      Promise.all(asked.map(([year = 0, month = 0, day = 0]) => api.bsToAd(year, month, day))),
    ])
      .then(([today, days]) => live && setFound({ todayIso: today.gregorian, days }))
      .catch(() => live && setFound(null));
    return () => {
      live = false;
    };
  }, [key]);

  return found;
}

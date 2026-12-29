import { useSettings } from "../../../shared/context/settings-context";
import type { NumeralStyle } from "../../../shared/lib/numerals";

export interface Words extends ReturnType<typeof useSettings> {
  /** The digits the calendar is set to, for a Bikram Sambat date. */
  dates: NumeralStyle;
}

/** The settings, for sentences in one script: digits go with the words around
 * them, so English never says "२ hours". Only a Bikram Sambat date keeps the
 * calendar's own digits, and brings its month along; see `bsText`. */
export function useWords(): Words {
  const settings = useSettings();
  return {
    ...settings,
    numerals: settings.language === "ne" ? settings.numerals : "latin",
    dates: settings.numerals,
  };
}

import useSWR from "swr";
import { api } from "../../../shared/lib/ipc";
import { useWords } from "./use-words";

/** What a holiday is called on screen. The almanac has it only in Nepali, so a
 * window in English says the festival's English name, where there is one. */
export function useHolidayName(name: string | null | undefined): string | null {
  const { language } = useWords();
  const { data } = useSWR(language === "en" && name ? ["festival-of", name] : null, () =>
    api.festivalOf(name ?? ""),
  );
  return data ?? name ?? null;
}

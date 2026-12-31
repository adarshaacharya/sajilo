import type { useSettings } from "../context/settings-context";
import { digits } from "./numerals";

type Settings = ReturnType<typeof useSettings>;

/** Whole days from one ISO date to another. */
export function daysBetween(from: string, to: string): number {
  return Math.round((Date.parse(`${to}T00:00:00Z`) - Date.parse(`${from}T00:00:00Z`)) / 86_400_000);
}

/** "Today", "Tomorrow", "In 5 days", "3 days ago". */
export function relativeText(
  offset: number,
  t: Settings["t"],
  numerals: Settings["numerals"],
): string {
  if (offset === 0) return t("relative.today");
  if (offset === 1) return t("relative.tomorrow");
  if (offset === -1) return t("relative.yesterday");
  const n = digits(Math.abs(offset), numerals);
  return offset > 0
    ? t("relative.in-days").replace("{n}", n)
    : t("relative.days-ago").replace("{n}", n);
}

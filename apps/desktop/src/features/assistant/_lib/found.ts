import type { NepaliDate } from "../../../types/api/NepaliDate";
import type { PlanTime } from "../../../types/api/PlanTime";

/**
 * What an answer found, for the assistant to read before it does the next
 * thing asked for: the fact itself, in English and in figures, as short as it
 * can be. Nothing the user reads.
 */
export type Found = { [name: string]: string | number | boolean | null | undefined | Found[] };

/** Nothing was found, and why. What was to be done with it isn't done. */
export const nothing = (why: string): Found => ({ error: why });
export const NOT_REACHED = nothing("not reached");
/** The user's no to a change, and their yes. */
export const REFUSED: Found = { cancelled: "the user said no" };
export const DONE: Found = { ok: true };
/** It is on the screen, or on a page of its own, and can't be read from here. */
export const SHOWN: Found = { shown: "on a page" };

/**
 * As JSON, with a space after each comma and colon and without what isn't
 * known: the way the assistant's model has always been shown results. To a
 * small model other spacing is other text.
 */
export function written(found: Found): string {
  const each = Object.entries(found)
    .filter(([, value]) => value !== undefined && value !== null)
    .map(([name, value]) => {
      const text = Array.isArray(value)
        ? `[${value.map(written).join(", ")}]`
        : JSON.stringify(value);
      return `${JSON.stringify(name)}: ${text}`;
    });
  return `{${each.join(", ")}}`;
}

const two = (value: number) => String(value).padStart(2, "0");

/** A day, the way the assistant names one itself. */
export const foundDay = ({ year, month, day }: NepaliDate) =>
  `BS ${year}-${two(month)}-${two(day)}`;

export const foundTime = ({ hour, minute }: PlanTime) => `${two(hour)}:${two(minute)}`;

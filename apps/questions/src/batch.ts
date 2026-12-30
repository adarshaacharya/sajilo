/** What Sajilo sends once a day, and whether it has that shape. */

export type Asked = {
  question: string;
  /** Everything it was taken for, in order; none when it wasn't understood. */
  actions: string[];
  ending: (typeof ENDINGS)[number];
  spoken: boolean;
};

export type Batch = {
  sender: string;
  batch: string;
  version: string;
  model: string;
  language: (typeof LANGUAGES)[number];
  questions: Asked[];
};

/** More than anyone asks in a day; the rest goes with the next batch. */
export const MAX_QUESTIONS = 50;
const MAX_ACTIONS = 8;

/**
 * How it ended, which says whether the model was right: the answer was used, a
 * change was saved or cancelled, or the same was asked again in other words.
 */
const ENDINGS = ["used", "saved", "cancelled", "again", "none"] as const;
const LANGUAGES = ["en", "ne"] as const;

// v4 only: a v1 uuid would carry the sender's network card and the time.
const RANDOM_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-4[0-9a-f]{3}-[89ab][0-9a-f]{3}-[0-9a-f]{12}$/;
const VERSION = /^\d{1,4}\.\d{1,4}\.\d{1,4}(?:-[0-9A-Za-z.-]{1,16})?$/;
const MODEL = /^[a-z0-9][a-z0-9.-]{0,39}$/;
const ACTION = /^[a-z_]{1,40}$/;

function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function matches(value: unknown, pattern: RegExp): value is string {
  return typeof value === "string" && pattern.test(value);
}

export function isRandomId(value: unknown): value is string {
  return matches(value, RANDOM_ID);
}

function asked(value: unknown): Asked | null {
  if (!isObject(value)) return null;
  const { question, actions, spoken } = value;
  const ending = ENDINGS.find((known) => known === value.ending);
  if (typeof question !== "string" || typeof spoken !== "boolean" || ending === undefined) return null;
  if (!Array.isArray(actions) || actions.length > MAX_ACTIONS) return null;
  if (!actions.every((action) => matches(action, ACTION))) return null;
  return { question, actions, ending, spoken };
}

/** The batch, or `null` when any part of it isn't what the app sends. */
export function readBatch(value: unknown): Batch | null {
  if (!isObject(value)) return null;
  const { sender, batch, version, model } = value;
  const language = LANGUAGES.find((known) => known === value.language);
  if (!isRandomId(sender) || !isRandomId(batch) || language === undefined) return null;
  if (!matches(version, VERSION) || !matches(model, MODEL)) return null;
  if (!Array.isArray(value.questions) || value.questions.length === 0) return null;
  if (value.questions.length > MAX_QUESTIONS) return null;
  const questions = value.questions.map(asked);
  if (!questions.every((question) => question !== null)) return null;
  return { sender, batch, version, model, language, questions };
}

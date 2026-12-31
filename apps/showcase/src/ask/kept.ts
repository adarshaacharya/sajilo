/**
 * What the visitor has "saved": the same in every window on the page, as the
 * app's own database is behind all of its windows. Nothing is stored; a page
 * loaded again starts afresh.
 */
import type { DayPlan } from "../../../desktop/src/shared/lib/ipc";
import { emit, listen } from "./event";

export interface Kept {
  settings: Record<string, unknown>;
  plans: DayPlan[];
  /** The lines of today's note. */
  note: string[];
}

const { searchParams } = new URL(window.location.href);
/** As the page looks now: a visitor's own theme isn't something they asked
 * the assistant for, so it stays when the rest starts afresh. */
const looks = {
  theme: searchParams.get("theme") ?? "dark",
  accent: searchParams.get("accent") ?? "marigold",
};
const fresh = (): Kept => ({
  settings: { language: "en", numeralStyle: "latin", ...looks },
  plans: [],
  note: [],
});

export let kept = fresh();

/** Goes out first, so that whoever hears of a change finds it already made. */
const KEPT = "sajilo-ask://kept";
/** A window that opened later asks how things stand. */
const HELLO = "sajilo-ask://hello";

const CHANGED = {
  settings: "sajilo://settings-changed",
  plans: "sajilo://plans-changed",
  note: "sajilo://notes-changed",
} as const;

const share = () => emit(KEPT, kept);

function announce(what: keyof Kept, payload: unknown) {
  void share();
  void emit(CHANGED[what], payload);
}

/** Changes settings, and answers with what puts them back. */
export function set(changes: Record<string, unknown>): () => void {
  const before = Object.fromEntries(
    Object.keys(changes).map((name) => [name, kept.settings[name] ?? null]),
  );
  kept = { ...kept, settings: { ...kept.settings, ...changes } };
  for (const name of ["theme", "accent"] as const) {
    if (typeof changes[name] === "string") looks[name] = changes[name];
  }
  announce("settings", changes);
  return () => void set(before);
}

export function setPlans(change: (plans: DayPlan[]) => DayPlan[]) {
  kept = { ...kept, plans: change(kept.plans) };
  announce("plans", null);
}

export const TODAYS_NOTE = "today";
export function setNote(change: (lines: string[]) => string[]) {
  kept = { ...kept, note: change(kept.note) };
  announce("note", { id: TODAYS_NOTE, revision: revision() });
}
export const revision = () => kept.note.length + 1;

export function startAfresh() {
  kept = fresh();
  // Its stopwatch too, which is kept beside the settings.
  announce("settings", { "stopwatch.v1": null });
  void emit("sajilo://radio-order", { kind: "stop" });
  void emit(CHANGED.plans, null);
  void emit(CHANGED.note, { id: null, revision: null });
}

void listen(KEPT, ({ payload }: { payload: Kept }) => {
  kept = payload;
  const { theme, accent } = payload.settings;
  Object.assign(looks, { theme, accent });
});
void listen(HELLO, () => void share());
export const askHowThingsStand = () => emit(HELLO);

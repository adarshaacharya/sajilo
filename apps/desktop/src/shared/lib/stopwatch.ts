import { useEffect, useState, useSyncExternalStore } from "react";
import { api } from "./ipc";
import { SETTINGS_CHANGED } from "./settings-changed";

/**
 * The stopwatch, kept as timestamps rather than ticks: time since `startedAt`
 * plus what earlier runs added up to. So it stays exact while the popover is
 * hidden, and carries on across a restart, because nothing has to keep
 * counting. One stopwatch for the whole app: Tools shows it, and the mini
 * view does too while it has time on it, and so does the assistant's window:
 * whatever starts it in one window tells the others.
 */
export interface StopwatchState {
  /** When the current run began (epoch ms), or null while stopped. */
  startedAt: number | null;
  /** Milliseconds from earlier runs, before the last pause. */
  banked: number;
  /** The total at each lap, in milliseconds, oldest first. */
  laps: number[];
}

const KEY = "stopwatch.v1";
/** Tells every window how it stands, whenever one of them starts or stops it. */
const CHANGED = "sajilo://stopwatch";
const EMPTY: StopwatchState = { startedAt: null, banked: 0, laps: [] };

let state: StopwatchState = EMPTY;
let loading: Promise<void> | null = null;
/** Told by this window, and on its way back to it. */
const told = new Set<string>();
const listeners = new Set<() => void>();

function publish(next: StopwatchState, save = true) {
  state = next;
  for (const listener of listeners) listener();
  if (!save) return;
  api.setSetting(KEY, next).catch(() => {});
  told.add(JSON.stringify(next));
  import("@tauri-apps/api/event").then(({ emit }) => emit(CHANGED, next)).catch(() => {});
}

function accept(saved: unknown) {
  const next = saved as StopwatchState | null | undefined;
  if (next === null) publish(EMPTY, false);
  else if (
    next &&
    typeof next.banked === "number" &&
    Array.isArray(next.laps) &&
    (next.startedAt === null || typeof next.startedAt === "number")
  ) {
    publish(next, false);
  }
}

async function follow() {
  const { listen } = await import("@tauri-apps/api/event");
  await listen(CHANGED, ({ payload }) => {
    if (!told.delete(JSON.stringify(payload))) accept(payload);
  });
  // Reset, or put back, by the shell.
  await listen<Record<string, unknown>>(SETTINGS_CHANGED, ({ payload }) => {
    if (payload && KEY in payload) accept(payload[KEY]);
  });
}

/** Reads how it was left, once. Nothing may start or stop it before that. */
export function ready(): Promise<void> {
  loading ??= api
    .getSetting(KEY)
    .then(accept)
    .catch(() => {})
    .then(() => {
      follow().catch(() => {});
    });
  return loading;
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  void ready();
  return () => listeners.delete(listener);
}

export function useStopwatch(): StopwatchState {
  return useSyncExternalStore(
    subscribe,
    () => state,
    () => state,
  );
}

export function elapsed(watch: StopwatchState, now = Date.now()): number {
  return watch.banked + (watch.startedAt === null ? 0 : Math.max(0, now - watch.startedAt));
}

export function isRunning(watch: StopwatchState): boolean {
  return watch.startedAt !== null;
}

export function start() {
  if (state.startedAt !== null) return;
  publish({ ...state, startedAt: Date.now() });
}

export function pause() {
  if (state.startedAt === null) return;
  publish({ ...state, banked: elapsed(state), startedAt: null });
}

export function toggle() {
  if (state.startedAt === null) start();
  else pause();
}

export function lap() {
  if (state.startedAt === null) return;
  publish({ ...state, laps: [...state.laps, elapsed(state)] });
}

export function reset() {
  publish(EMPTY);
}

/**
 * The current reading, redrawn every animation frame while running (for the
 * hundredths) and left alone while stopped. `fps` lowers the rate where a
 * frame-by-frame redraw would be wasted, as on the mini strip.
 */
export function useElapsed(watch: StopwatchState, fps?: number): number {
  const [now, setNow] = useState(() => Date.now());
  const running = watch.startedAt !== null;
  useEffect(() => {
    if (!running) return;
    let frame = 0;
    let timer = 0;
    if (fps) {
      timer = window.setInterval(() => setNow(Date.now()), 1000 / fps);
    } else {
      const tick = () => {
        setNow(Date.now());
        frame = requestAnimationFrame(tick);
      };
      frame = requestAnimationFrame(tick);
    }
    return () => {
      cancelAnimationFrame(frame);
      window.clearInterval(timer);
    };
  }, [running, fps]);
  return elapsed(watch, running ? now : undefined);
}

/** Splits milliseconds into the parts the clock face shows. */
export function parts(ms: number) {
  const total = Math.floor(ms / 10);
  return {
    hours: Math.floor(total / 360000),
    minutes: Math.floor(total / 6000) % 60,
    seconds: Math.floor(total / 100) % 60,
    hundredths: total % 100,
  };
}

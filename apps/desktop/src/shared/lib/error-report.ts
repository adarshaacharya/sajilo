import { api } from "./ipc";

/** Where an error was caught; the shell's `error_report::Place`. */
type ErrorPlace = "screen" | "script" | "link" | "update";

/** Everyday, and nothing to fix: no internet, or a request given up on. */
const ROUTINE = /ResizeObserver|Script error|abort|network|offline|timed out|sending request/i;

/**
 * Sends what broke to Sajilo's developer. Fire and forget. The shell takes out
 * anything personal and decides whether it goes; see `commands::error_report`.
 */
export function reportError(place: ErrorPlace, error: unknown): void {
  const trace = error instanceof Error ? (error.stack ?? null) : null;
  api.reportError(place, String(error), trace).catch(() => {});
}

/** Reports whatever nothing else caught, for as long as the window lives. */
export function watchErrors(): void {
  const uncaught = (error: unknown) => {
    if (!ROUTINE.test(String(error))) reportError("script", error);
  };
  window.addEventListener("error", (event) => uncaught(event.error ?? event.message));
  window.addEventListener("unhandledrejection", (event) => uncaught(event.reason));
}

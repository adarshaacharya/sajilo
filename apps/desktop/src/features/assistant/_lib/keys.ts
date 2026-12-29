import { createContext, useContext, useEffect, useRef } from "react";
import { hasTrayIcon } from "../../../shared/lib/platform";

/** The keys the window works by. Saving never sits on a plain Enter: a second
 * one, from asking, would save what nobody had read. */
export type Key = "enter" | "save" | "undo" | "copy" | "escape";

const COMMAND = hasTrayIcon ? "Ctrl" : "⌘";

export const KEY_LABELS: Record<Key, string> = {
  enter: "↵",
  save: `${COMMAND} ↵`,
  undo: `${COMMAND} Z`,
  copy: `${COMMAND} ⇧ C`,
  escape: "Esc",
};

/** The next request is being typed: the keys are for that, not for what is
 * still on the screen. */
export const Begun = createContext(false);

/** An Enter this soon after something appeared was meant for what was there
 * before. */
const SETTLED_MS = 500;

function isPressed(key: Key, event: KeyboardEvent): boolean {
  const command = event.metaKey || event.ctrlKey;
  switch (key) {
    case "enter":
      return event.key === "Enter" && !command;
    case "save":
      return event.key === "Enter" && command;
    case "undo":
      return event.key.toLowerCase() === "z" && command && !event.shiftKey;
    // With Shift: without it, that copies the words picked out in the bar.
    case "copy":
      return event.key.toLowerCase() === "c" && command && event.shiftKey;
    case "escape":
      return event.key === "Escape";
  }
}

/** Runs `press` on that key, wherever in the window the keyboard is. */
export function useKey(key: Key | undefined, press: () => void, enabled = true) {
  const begun = useContext(Begun);
  const latest = useRef(press);
  latest.current = press;
  useEffect(() => {
    if (!key || !enabled || begun) return;
    const since = performance.now();
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.isComposing || event.defaultPrevented || !isPressed(key, event)) return;
      // On a button, Enter is that button's.
      if (key === "enter" && event.target instanceof HTMLButtonElement) return;
      event.preventDefault();
      if (event.repeat || (key === "enter" && performance.now() - since < SETTLED_MS)) return;
      latest.current();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [key, enabled, begun]);
}

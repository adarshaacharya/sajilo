import { useCallback, useEffect, useRef, useState } from "react";
import useSWR from "swr";
import type { ShortcutTarget } from "../../types/api/ShortcutTarget";
import { api } from "./ipc";
import { isLinux, isWindows } from "./platform";

const isMac = !isWindows && !isLinux;
export const SHORTCUT_OFF = "off";

/** Modifier keys, in the order the shell expects them, as the keyboard event
 * reports them held. */
const MODIFIERS = [
  ["Control", (event: KeyboardEvent) => event.ctrlKey],
  ["Alt", (event: KeyboardEvent) => event.altKey],
  ["Shift", (event: KeyboardEvent) => event.shiftKey],
  ["Super", (event: KeyboardEvent) => event.metaKey],
] as const;

/**
 * The key pressed, as the shell names it. On Windows and Linux a shortcut is
 * listened for by the letter a key types, not where it sits, so on an AZERTY
 * or QWERTZ keyboard the key labelled A must be stored as `KeyA` even though
 * it sits where QWERTY's Q does. A Nepali layout types Devanagari, so there
 * the position (`event.code`) is what matches. macOS listens by position,
 * and Option changes `event.key` there, so it keeps `event.code`.
 */
function pressedKey(event: KeyboardEvent): string {
  if (!isMac && event.key.length === 1) {
    if (/^[a-z]$/i.test(event.key)) return `Key${event.key.toUpperCase()}`;
    if (/^[0-9]$/.test(event.key)) return `Digit${event.key}`;
  }
  return event.code;
}

/** Keys that only modify, so pressing one alone isn't the end of a shortcut. */
const MODIFIER_CODE = /^(Control|Alt|Shift|Meta|OS)(Left|Right)?$/;

/** One stored key as the keyboard in front of the user labels it: Ctrl, Alt,
 * Shift and Win, and on a Mac its signs with their names, as not everyone
 * knows which key ⌥ is. `KeyN` is N. */
export function keyLabel(key: string): string {
  switch (key) {
    case "CommandOrControl":
      return isMac ? "⌘ Command" : "Ctrl";
    case "Super":
      return isMac ? "⌘ Command" : isWindows ? "Win" : "Super";
    case "Control":
      return isMac ? "⌃ Control" : "Ctrl";
    case "Alt":
      return isMac ? "⌥ Option" : "Alt";
    case "Shift":
      return isMac ? "⇧ Shift" : "Shift";
    case "ArrowUp":
      return "↑";
    case "ArrowDown":
      return "↓";
    case "ArrowLeft":
      return "←";
    case "ArrowRight":
      return "→";
    case "Minus":
      return "-";
    case "Equal":
      return "=";
    case "Comma":
      return ",";
    case "Period":
      return ".";
    case "Slash":
      return "/";
    case "Backslash":
      return "\\";
    case "Semicolon":
      return ";";
    case "Quote":
      return "'";
    case "Backquote":
      return "`";
    case "BracketLeft":
      return "[";
    case "BracketRight":
      return "]";
    default:
      return key.replace(/^Key/, "").replace(/^Digit/, "");
  }
}

/** The same without a Mac's names for its signs, where there is little room. */
export function shortKeyLabel(key: string): string {
  const label = keyLabel(key);
  return isMac ? label.replace(/^([⌘⌃⌥⇧]) .*/, "$1") : label;
}

/** The keys held down right now, named as in a stored shortcut. */
export function useHeldKeys(): string[] {
  const [held, setHeld] = useState<string[]>([]);
  useEffect(() => {
    const look = (event: KeyboardEvent) => {
      const mods = MODIFIERS.filter(([, on]) => on(event)).map(([name]) => name);
      const other = event.type === "keydown" && !MODIFIER_CODE.test(event.code);
      setHeld(other ? [...mods, pressedKey(event)] : mods);
    };
    const none = () => setHeld([]);
    window.addEventListener("keydown", look);
    window.addEventListener("keyup", look);
    window.addEventListener("blur", none);
    return () => {
      window.removeEventListener("keydown", look);
      window.removeEventListener("keyup", look);
      window.removeEventListener("blur", none);
    };
  }, []);
  return held;
}

/** One shortcut as it stands, shared by everything that shows it. */
export const useShortcut = (target: ShortcutTarget) =>
  useSWR(["shortcut", target], () => api.globalShortcut(target));

/**
 * Records new keys for `target` by pressing them. The shell decides what is
 * allowed (two modifiers, or one with a function key); why it said no is in
 * `problem`, as one of its codes.
 */
export function useShortcutRecorder(target: ShortcutTarget) {
  const { data: shortcut, mutate } = useShortcut(target);
  const [recording, setRecording] = useState(false);
  const [held, setHeld] = useState<string[]>([]);
  const [problem, setProblem] = useState<string | null>(null);
  // Held keys repeat: the first full combination is the one kept.
  const saving = useRef(false);
  const listening = useRef(false);

  const load = useCallback(() => void mutate(), [mutate]);
  const forget = useCallback(() => setProblem(null), []);

  const stop = useCallback(() => {
    listening.current = false;
    setRecording(false);
    setHeld([]);
    void api.globalShortcutsRecording(false).catch(() => {});
  }, []);

  const start = useCallback(() => {
    setProblem(null);
    listening.current = true;
    setRecording(true);
    // Let go of the current keys, so pressing them again records them
    // rather than opening something.
    void api.globalShortcutsRecording(true).catch(() => {});
  }, []);

  const save = useCallback(
    (value: string) => {
      if (saving.current) return;
      saving.current = true;
      api
        .setGlobalShortcut(target, value)
        .then(() => setProblem(null))
        .catch((error) => setProblem(String(error)))
        .finally(() => {
          saving.current = false;
          stop();
          load();
        });
    },
    [load, stop, target],
  );

  useEffect(() => {
    if (!recording) return;
    const down = (event: KeyboardEvent) => {
      event.preventDefault();
      event.stopPropagation();
      if (event.code === "Escape" && !MODIFIERS.some(([, on]) => on(event))) {
        stop();
        return;
      }
      const mods = MODIFIERS.filter(([, on]) => on(event)).map(([name]) => name);
      if (MODIFIER_CODE.test(event.code)) {
        setHeld(mods);
        return;
      }
      save([...mods, pressedKey(event)].join("+"));
    };
    const up = (event: KeyboardEvent) => {
      setHeld(MODIFIERS.filter(([, on]) => on(event)).map(([name]) => name));
    };
    window.addEventListener("keydown", down, true);
    window.addEventListener("keyup", up, true);
    window.addEventListener("blur", stop);
    return () => {
      window.removeEventListener("keydown", down, true);
      window.removeEventListener("keyup", up, true);
      window.removeEventListener("blur", stop);
    };
  }, [recording, save, stop]);

  // Leaving Settings mid-recording gives the old keys back.
  useEffect(
    () => () => {
      if (listening.current) void api.globalShortcutsRecording(false).catch(() => {});
    },
    [],
  );

  return { shortcut, recording, held, problem, start, stop, save, load, forget };
}

export type ShortcutRecorder = ReturnType<typeof useShortcutRecorder>;

import { useCallback, useEffect, useRef, useState } from "react";
import useSWR from "swr";
import type { ShortcutTarget } from "../../types/api/ShortcutTarget";
import { useSettings } from "../context/settings-context";
import { api } from "../lib/ipc";
import { isLinux, isWindows } from "../lib/platform";
import { CONTROL } from "./control";
import { Icon } from "./icon";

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
function keyLabel(key: string): string {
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

/** A sentence that names keys, as this keyboard labels them. */
const named = (text: string) =>
  text.replaceAll("{alt}", keyLabel("Alt")).replaceAll("{ctrl}", keyLabel("Control"));

export function Keys({ keys }: { keys: string[] }) {
  return (
    <span className="flex items-center gap-0.5">
      {keys.map((key) => (
        <kbd key={key} className="shortcut-key">
          {keyLabel(key)}
        </kbd>
      ))}
    </span>
  );
}

/** One shortcut as it stands, shared by everything that shows it. */
export const useShortcut = (target: ShortcutTarget) =>
  useSWR(["shortcut", target], () => api.globalShortcut(target));

/**
 * Which keys open something from any app, recorded by pressing them, or
 * none. Off until someone records one. The shell decides what's allowed (two
 * modifiers, or one with a function key) and says why when it isn't.
 */
export function ShortcutField({
  target,
  hint,
  wayland,
}: {
  target: ShortcutTarget;
  /** What the shortcut does, under the keys. */
  hint: string;
  /** What to do instead on Wayland. */
  wayland: string;
}) {
  const { t } = useSettings();
  const { data: shortcut, mutate: load } = useShortcut(target);
  const [recording, setRecording] = useState(false);
  const [held, setHeld] = useState<string[]>([]);
  const [problem, setProblem] = useState<string | null>(null);
  const field = useRef<HTMLButtonElement>(null);
  // Held keys repeat: the first full combination is the one kept.
  const saving = useRef(false);
  const listening = useRef(false);

  const why = useCallback(
    (error: unknown) => {
      const code = String(error);
      if (code === "needs-modifier") return t("settings.shortcut-needs-modifier");
      if (code === "in-use") return t("settings.shortcut-in-use");
      if (code === "reserved") return t("settings.shortcut-reserved");
      if (code === "altgr") return t("settings.shortcut-altgr");
      if (code === "unreadable") return t("settings.shortcut-unreadable");
      return t("settings.shortcut-taken");
    },
    [t],
  );

  const stop = useCallback(() => {
    listening.current = false;
    setRecording(false);
    setHeld([]);
    void api.globalShortcutsRecording(false).catch(() => {});
  }, []);

  const start = () => {
    setProblem(null);
    listening.current = true;
    setRecording(true);
    // Let go of the current keys, so pressing them again records them
    // rather than opening something.
    void api.globalShortcutsRecording(true).catch(() => {});
    field.current?.focus();
  };

  const save = useCallback(
    (value: string) => {
      if (saving.current) return;
      saving.current = true;
      api
        .setGlobalShortcut(target, value)
        .then(() => setProblem(null))
        .catch((error) => setProblem(why(error)))
        .finally(() => {
          saving.current = false;
          stop();
          void load();
        });
    },
    [load, stop, target, why],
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

  if (!shortcut) return null;
  const on = shortcut.current !== SHORTCUT_OFF;

  const note =
    problem ??
    (recording
      ? t("settings.shortcut-recording-hint")
      : shortcut.wayland
        ? wayland
        : !shortcut.working
          ? t("settings.shortcut-taken")
          : hint);

  return (
    <div className="space-y-1.5">
      <div className="flex items-center gap-1.5">
        <button
          ref={field}
          type="button"
          onClick={recording ? stop : start}
          aria-pressed={recording}
          className={`${CONTROL} shortcut-field flex cursor-pointer items-center gap-1.5 text-left${
            recording ? " is-recording" : ""
          }`}
        >
          {recording ? (
            held.length > 0 ? (
              <Keys keys={held} />
            ) : (
              <span className="text-accent-mark">{t("settings.shortcut-press")}</span>
            )
          ) : on ? (
            <Keys keys={shortcut.current.split("+")} />
          ) : (
            <span className="text-text-muted">{t("settings.shortcut-off")}</span>
          )}
          <span className="flex-1" />
          {!recording && (
            <span className="text-[10px] text-text-muted">
              {on ? t("settings.shortcut-change") : t("settings.shortcut-record")}
            </span>
          )}
        </button>
        {on && !recording && (
          <button
            type="button"
            className="icon-btn shrink-0"
            onClick={() => save(SHORTCUT_OFF)}
            aria-label={t("settings.shortcut-turn-off")}
            title={t("settings.shortcut-turn-off")}
          >
            <Icon name="close" className="size-3" />
          </button>
        )}
      </div>
      <p className="text-[10.5px] leading-snug text-text-muted">{named(note)}</p>
    </div>
  );
}

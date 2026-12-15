import { useCallback, useEffect, useRef, useState } from "react";
import { CONTROL, CONTROL_LABEL } from "../../../shared/components/control";
import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { isLinux, isWindows } from "../../../shared/lib/platform";
import type { QuickNoteShortcut } from "../../../types/api/QuickNoteShortcut";
import { SettingsSection } from "./settings-section";

const isMac = !isWindows && !isLinux;
const OFF = "off";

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

/** One stored key as the keyboard in front of the user labels it: ⌘ ⌥ ⇧ ⌃
 * on a Mac, Ctrl, Alt, Shift and Win elsewhere; `KeyN` is N. */
function keyLabel(key: string): string {
  switch (key) {
    case "CommandOrControl":
      return isMac ? "⌘" : "Ctrl";
    case "Super":
      return isMac ? "⌘" : isWindows ? "Win" : "Super";
    case "Control":
      return isMac ? "⌃" : "Ctrl";
    case "Alt":
      return isMac ? "⌥" : "Alt";
    case "Shift":
      return isMac ? "⇧" : "Shift";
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

function Keys({ keys }: { keys: string[] }) {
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

/**
 * Which keys open the quick note from any app, recorded by pressing them, or
 * none. Off until someone records one. The shell decides what's allowed (two
 * modifiers, or one with a function key) and says why when it isn't.
 */
export function QuickNoteShortcutSection() {
  const { t } = useSettings();
  const [shortcut, setShortcut] = useState<QuickNoteShortcut | null>(null);
  const [recording, setRecording] = useState(false);
  const [held, setHeld] = useState<string[]>([]);
  const [problem, setProblem] = useState<string | null>(null);
  const field = useRef<HTMLButtonElement>(null);
  // Held keys repeat: the first full combination is the one kept.
  const saving = useRef(false);
  const listening = useRef(false);

  const load = useCallback(
    () =>
      api
        .quickNoteShortcut()
        .then((current) => {
          setShortcut(current);
          if (!current.working) setProblem(t("settings.quick-note-taken"));
        })
        .catch(() => {}),
    [t],
  );

  // biome-ignore lint/correctness/useExhaustiveDependencies: once, on open
  useEffect(() => {
    void load();
  }, []);

  const why = useCallback(
    (error: unknown) => {
      const code = String(error);
      if (code === "needs-modifier") return t("settings.quick-note-needs-modifier");
      if (code === "reserved") return t("settings.quick-note-reserved");
      if (code === "altgr") return t("settings.quick-note-altgr");
      if (code === "unreadable") return t("settings.quick-note-unreadable");
      return t("settings.quick-note-taken");
    },
    [t],
  );

  const stop = useCallback(() => {
    listening.current = false;
    setRecording(false);
    setHeld([]);
    void api.quickNoteShortcutListening(false).catch(() => {});
  }, []);

  const start = () => {
    setProblem(null);
    listening.current = true;
    setRecording(true);
    // Let go of the current keys, so pressing them again records them
    // rather than opening the quick note.
    void api.quickNoteShortcutListening(true).catch(() => {});
    field.current?.focus();
  };

  const save = useCallback(
    (value: string) => {
      if (saving.current) return;
      saving.current = true;
      api
        .setQuickNoteShortcut(value)
        .then(() => setProblem(null))
        .catch((error) => setProblem(why(error)))
        .finally(() => {
          saving.current = false;
          stop();
          void load();
        });
    },
    [load, stop, why],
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
      if (listening.current) void api.quickNoteShortcutListening(false).catch(() => {});
    },
    [],
  );

  if (!shortcut) return null;
  const on = shortcut.current !== OFF;

  return (
    <SettingsSection
      title={t("notes.quick-note")}
      footnote={
        problem ??
        (recording
          ? t("settings.quick-note-recording-hint")
          : shortcut.wayland
            ? t("settings.quick-note-wayland")
            : t("settings.quick-note-hint"))
      }
    >
      <div>
        <span className={CONTROL_LABEL}>{t("settings.quick-note-shortcut")}</span>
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
                <span className="text-accent-mark">{t("settings.quick-note-press")}</span>
              )
            ) : on ? (
              <Keys keys={shortcut.current.split("+")} />
            ) : (
              <span className="text-text-muted">{t("settings.quick-note-off")}</span>
            )}
            <span className="flex-1" />
            {!recording && (
              <span className="text-[10px] text-text-muted">
                {on ? t("settings.quick-note-change") : t("settings.quick-note-record")}
              </span>
            )}
          </button>
          {on && !recording && (
            <button
              type="button"
              className="icon-btn shrink-0"
              onClick={() => save(OFF)}
              aria-label={t("settings.quick-note-turn-off")}
              title={t("settings.quick-note-turn-off")}
            >
              <Icon name="close" className="size-3" />
            </button>
          )}
        </div>
      </div>
    </SettingsSection>
  );
}

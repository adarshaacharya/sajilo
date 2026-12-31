import { useRef } from "react";
import type { ShortcutTarget } from "../../types/api/ShortcutTarget";
import { useSettings } from "../context/settings-context";
import type { translate } from "../lib/i18n";
import { keyLabel, SHORTCUT_OFF, useShortcutRecorder } from "../lib/shortcut";
import { CONTROL } from "./control";
import { Icon } from "./icon";

/** Why the shell wouldn't take the keys, in words. */
const PROBLEMS: Record<string, Parameters<typeof translate>[0]> = {
  "needs-modifier": "settings.shortcut-needs-modifier",
  "in-use": "settings.shortcut-in-use",
  reserved: "settings.shortcut-reserved",
  altgr: "settings.shortcut-altgr",
  unreadable: "settings.shortcut-unreadable",
};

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
  const { shortcut, recording, held, problem, start, stop, save } = useShortcutRecorder(target);
  const field = useRef<HTMLButtonElement>(null);

  if (!shortcut) return null;
  const on = shortcut.current !== SHORTCUT_OFF;

  const note = problem
    ? t(PROBLEMS[problem] ?? "settings.shortcut-taken")
    : recording
      ? t("settings.shortcut-recording-hint")
      : shortcut.wayland
        ? wayland
        : !shortcut.working
          ? t("settings.shortcut-taken")
          : hint;

  return (
    <div className="space-y-1.5">
      <div className="flex items-center gap-1.5">
        <button
          ref={field}
          type="button"
          onClick={() => {
            if (recording) return stop();
            start();
            field.current?.focus();
          }}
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

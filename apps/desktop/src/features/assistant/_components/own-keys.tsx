import { useSettings } from "../../../shared/context/settings-context";
import { keyLabel, useHeldKeys, useShortcutRecorder } from "../../../shared/lib/shortcut";
import { whyNot, works } from "./ask-keys";
import { Note, NoteButton } from "./note";

/**
 * The keys that open the assistant from any app, where it has just arrived:
 * to be tried there and then, or changed by pressing others. They work
 * already, so nobody has to do anything here.
 */
export function OwnKeys() {
  const { t } = useSettings();
  const recorder = useShortcutRecorder("assistant");
  const { shortcut, recording, held, problem, start, stop } = recorder;
  const down = useHeldKeys();
  if (!shortcut) return null;
  if (shortcut.wayland) return <Note>{t("settings.ask-wayland")}</Note>;
  const working = works(recorder);
  const keys = recording ? held : working ? shortcut.current.split("+") : [];
  return (
    <section className="mb-3.5 text-center" aria-label={t("assistant.open-anywhere")}>
      <p className="text-[13px] font-medium">
        {t(recording ? "assistant.hold-keys" : "assistant.open-anywhere")}
      </p>
      {(recording || working) && (
        <div
          className={`mt-2 flex min-h-10 items-center justify-center gap-1.5 text-[13px] text-text-secondary ${recording ? "rounded-lg border border-dashed border-control-border" : ""}`}
        >
          {keys.length === 0 && t("assistant.press-keys")}
          {keys.map((key) => (
            <kbd
              key={key}
              className={`min-w-[38px] rounded-md border bg-surface px-[11px] font-(family-name:--font-ui) text-[13px] leading-[30px] font-medium transition-transform duration-80 ${recording || down.includes(key) ? "translate-y-0.5 border-accent-mark text-accent-mark" : "border-b-3 border-control-border text-text"}`}
            >
              {keyLabel(key)}
            </kbd>
          ))}
        </div>
      )}
      <Note className="mt-[5px]" role="status">
        {problem
          ? whyNot(problem, t)
          : !recording && working && <span>{t("assistant.try-keys")}</span>}
        <NoteButton
          onClick={(event) => {
            // Or a space among the new keys would press it again.
            event.currentTarget.blur();
            if (recording) stop();
            else start();
          }}
        >
          {t(
            recording
              ? "assistant.cancel"
              : working
                ? "assistant.change-keys"
                : "assistant.set-shortcut",
          )}
        </NoteButton>
      </Note>
    </section>
  );
}

import { useSettings } from "../../../shared/context/settings-context";
import { keyLabel, useHeldKeys, useShortcutRecorder } from "../../../shared/lib/shortcut";
import { whyNot, works } from "./ask-keys";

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
  if (shortcut.wayland) return <p className="get__note">{t("settings.ask-wayland")}</p>;
  const working = works(recorder);
  const keys = recording ? held : working ? shortcut.current.split("+") : [];
  return (
    <section className="keys" aria-label={t("assistant.open-anywhere")}>
      <p>{t(recording ? "assistant.hold-keys" : "assistant.open-anywhere")}</p>
      {(recording || working) && (
        <div className={`keys__row${recording ? " is-recording" : ""}`}>
          {keys.length === 0 && t("assistant.press-keys")}
          {keys.map((key) => (
            <kbd key={key} className={recording || down.includes(key) ? "is-down" : ""}>
              {keyLabel(key)}
            </kbd>
          ))}
        </div>
      )}
      <p className="get__note" role="status">
        {problem
          ? whyNot(problem, t)
          : !recording && working && <span>{t("assistant.try-keys")}</span>}
        <button
          type="button"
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
        </button>
      </p>
    </section>
  );
}

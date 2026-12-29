import { useSettings } from "../../../shared/context/settings-context";

/** How many of the latest moments are drawn. */
export const MOMENTS = 36;

/**
 * The microphone at work: a line that moves with the voice, and the two ways
 * to end it. It also ends by itself after a pause, but nobody has to wait for
 * that, or wonder whether it noticed.
 *
 * `loudness` is the latest moments, 0 to 1, oldest first; none until the
 * microphone hears. Until it does, this must not say so: what is said then is
 * lost.
 */
export function Listening({
  loudness,
  onSend,
  onCancel,
}: {
  loudness: readonly number[];
  onSend: () => void;
  onCancel: () => void;
}) {
  const { t } = useSettings();
  const opened = loudness.length > 0;
  const quiet = Array.from({ length: MOMENTS - loudness.length }, () => 0);
  return (
    <section>
      <div className={opened ? undefined : "assistant__late"} aria-live="assertive">
        <h1 className="assistant__title">
          {t(opened ? "assistant.listening" : "assistant.opening-microphone")}
        </h1>
        <p className="assistant__muted">
          {t(opened ? "assistant.listening-hint" : "assistant.opening-microphone-hint")}
        </p>
      </div>
      <div className={`assistant__bars${opened ? "" : " is-still"}`} aria-hidden="true">
        {[...quiet, ...loudness].map((level, index) => (
          <span
            // biome-ignore lint/suspicious/noArrayIndexKey: a place on the line, not a thing
            key={index}
            style={{ transform: `scaleY(${Math.max(0.08, level)})` }}
          />
        ))}
      </div>
      <div className="flex gap-2.5">
        <button type="button" className="assistant__btn assistant__btn--big" onClick={onCancel}>
          {t("assistant.cancel-listening")}
          <kbd className="assistant__key">Esc</kbd>
        </button>
        <button
          type="button"
          disabled={!opened}
          className="assistant__btn assistant__btn--big assistant__btn--main"
          onClick={onSend}
        >
          {t("assistant.send")}
          <kbd className="assistant__key">↵</kbd>
        </button>
      </div>
    </section>
  );
}

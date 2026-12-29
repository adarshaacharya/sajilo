import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";

/** How many of the latest moments are drawn. */
export const MOMENTS = 44;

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
        <p className="assistant__note">
          {t(opened ? "assistant.listening-hint" : "assistant.opening-microphone-hint")}
        </p>
      </div>
      <div className="assistant__bar assistant__bar--listening">
        <button type="button" className="assistant__quiet" onClick={onCancel} title="Esc">
          {t("assistant.cancel-listening")}
        </button>
        <div className={`assistant__wave${opened ? "" : " is-still"}`} aria-hidden="true">
          {[...quiet, ...loudness].map((level, index) => (
            <span
              // biome-ignore lint/suspicious/noArrayIndexKey: a place on the line, not a thing
              key={index}
              style={{ transform: `scaleY(${Math.max(0.1, level)})` }}
            />
          ))}
        </div>
        <button
          type="button"
          disabled={!opened}
          className="assistant__gold"
          onClick={onSend}
          title="↵"
        >
          <Icon name="send" className="size-3.5" />
          {t("assistant.send")}
        </button>
      </div>
    </section>
  );
}

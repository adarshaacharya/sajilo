import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";

/** How many of the latest moments are drawn. */
export const MOMENTS = 44;

/**
 * The microphone at work, in the bar's own row: a line that moves with the
 * voice, and the two ways to end it. It also ends by itself after a pause,
 * but nobody has to wait for that, or wonder whether it noticed.
 *
 * `loudness` is the latest moments, 0 to 1, oldest first; none until the
 * microphone hears. Until it does, this must not look as if it did: what is
 * said then is lost.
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
    <>
      <button
        type="button"
        className="assistant__small"
        onClick={onCancel}
        aria-label={t("assistant.cancel-listening")}
        title={`${t("assistant.cancel-listening")} (Esc)`}
      >
        <Icon name="close" className="size-3.5" />
      </button>
      <p className="sr-only" aria-live="assertive">
        {opened && t("assistant.listening")}
      </p>
      {opened ? (
        <div className="assistant__wave" aria-hidden="true">
          {[...quiet, ...loudness].map((level, index) => (
            <span
              // biome-ignore lint/suspicious/noArrayIndexKey: a place on the line, not a thing
              key={index}
              style={{ transform: `scaleY(${Math.max(0.1, level)})` }}
            />
          ))}
        </div>
      ) : (
        <p className="assistant__late" role="status">
          {t("assistant.opening-microphone")}
        </p>
      )}
      <button
        type="button"
        disabled={!opened}
        className="assistant__round"
        onClick={onSend}
        aria-label={t("assistant.send")}
        title={`${t("assistant.send")} (↵)`}
      >
        <Icon name="send" className="size-3.5" />
      </button>
    </>
  );
}

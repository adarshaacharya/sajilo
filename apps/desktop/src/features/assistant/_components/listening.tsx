import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";

/** Heights of the moving line, in pixels: uneven, as a voice is. */
const BARS = [10, 18, 28, 16, 34, 22, 38, 26, 14, 30, 20, 34, 16, 26, 12, 20, 10];

/** `opened` is whether the microphone hears yet. Until it does, this must not
 * say so: what is said then is lost. */
export function Listening({ opened }: { opened: boolean }) {
  const { t } = useSettings();
  return (
    <section className="flex items-center gap-3.5" aria-live="assertive">
      <span className="assistant__mic-badge">
        <Icon name="mic" className="size-5" />
      </span>
      {opened ? (
        <div className="min-w-0 flex-1">
          <h1 className="assistant__title">{t("assistant.listening")}</h1>
          <p className="assistant__muted">{t("assistant.listening-hint")}</p>
        </div>
      ) : (
        <div className="assistant__late min-w-0 flex-1">
          <h1 className="assistant__title">{t("assistant.opening-microphone")}</h1>
          <p className="assistant__muted">{t("assistant.opening-microphone-hint")}</p>
        </div>
      )}
      <div className={`assistant__bars${opened ? "" : " is-still"}`} aria-hidden="true">
        {BARS.map((height, index) => (
          <span
            // biome-ignore lint/suspicious/noArrayIndexKey: a fixed drawing
            key={index}
            style={{ height, animationDelay: `${index * -90}ms` }}
          />
        ))}
      </div>
    </section>
  );
}

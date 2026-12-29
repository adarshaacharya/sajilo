import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { openExternalLink, PRIVACY_URL } from "../../../shared/lib/external-link";
import type { PartsControl } from "../_lib/use-parts";

/** The tick without which nothing is downloaded. Gone once agreed to. */
export function Agree({ control }: { control: PartsControl }) {
  const { t } = useSettings();
  if (control.parts.agreed) return null;
  const [before, after] = t("assistant.agree").split("{terms}");
  return (
    <div className={`assistant-agree${control.nudge ? " assistant-agree--nudge" : ""}`}>
      <label className="flex min-w-0 flex-1 cursor-pointer items-center gap-3">
        <input
          type="checkbox"
          className="sr-only"
          checked={control.agreed}
          onChange={(event) => control.setAgreed(event.target.checked)}
        />
        <span className="assistant-agree__box" aria-hidden="true">
          {control.agreed && <Icon name="checkmark" className="size-3.5" />}
        </span>
        <span>
          {before}
          <button
            type="button"
            className="underline underline-offset-2 hover:text-accent"
            onClick={(event) => {
              event.preventDefault();
              openExternalLink(PRIVACY_URL);
            }}
          >
            {t("assistant.terms")}
          </button>
          {after}
        </span>
      </label>
    </div>
  );
}

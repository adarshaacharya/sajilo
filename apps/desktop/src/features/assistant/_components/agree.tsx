import { useEffect, useRef } from "react";
import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { openExternalLink, PRIVACY_URL } from "../../../shared/lib/external-link";
import { useMotionEnabled } from "../../../shared/lib/motion";
import type { PartsControl } from "../_lib/use-parts";

/** The tick without which nothing is downloaded. Gone once agreed to. */
export function Agree({ control }: { control: PartsControl }) {
  const { t } = useSettings();
  const moves = useMotionEnabled();
  const label = useRef<HTMLLabelElement>(null);
  const { nudge } = control;
  // At every press without the tick, not only the first.
  useEffect(() => {
    if (nudge === 0 || !moves) return;
    const to = (x: number) => ({ transform: `translateX(${x}px)` });
    label.current?.animate([to(0), to(-5), to(4), to(-2), to(0)], 360);
  }, [nudge, moves]);
  if (control.parts.agreed) return null;
  const [before, after] = t("assistant.agree").split("{terms}");
  return (
    <label ref={label} className={`assistant-agree${nudge > 0 ? " is-nudged" : ""}`}>
      <input
        type="checkbox"
        className="sr-only"
        checked={control.agreed}
        onChange={(event) => control.setAgreed(event.target.checked)}
      />
      <span className="assistant-agree__box" aria-hidden="true">
        {control.agreed && <Icon name="checkmark" className="size-2.5" />}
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
  );
}

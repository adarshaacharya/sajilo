import { useEffect, useRef } from "react";
import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { openExternalLink, TERMS_URL } from "../../../shared/lib/external-link";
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
    <label
      ref={label}
      className={`mx-auto mb-1.5 flex min-h-8 w-fit cursor-pointer items-center gap-[9px] text-[12px] ${nudge > 0 ? "text-text" : "text-text-secondary"}`}
    >
      <input
        type="checkbox"
        className="peer sr-only"
        checked={control.agreed}
        onChange={(event) => control.setAgreed(event.target.checked)}
      />
      <span
        className={`grid size-[15px] shrink-0 place-items-center rounded-xs border-[1.5px] peer-checked:border-text peer-checked:bg-text peer-checked:text-canvas peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-focus-visible:outline-accent-mark ${nudge > 0 ? "border-accent-mark" : "border-text-muted"}`}
        aria-hidden="true"
      >
        {control.agreed && <Icon name="checkmark" className="size-2.5" />}
      </span>
      <span>
        {before}
        <button
          type="button"
          className="underline underline-offset-2 hover:text-accent"
          onClick={(event) => {
            event.preventDefault();
            openExternalLink(TERMS_URL);
          }}
        >
          {t("assistant.terms")}
        </button>
        {after}
      </span>
    </label>
  );
}

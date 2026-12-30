import { type ReactNode, useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { useSettings } from "../../../shared/context/settings-context";

/** Asks before something is gone for good. The way out has the keyboard, and
 * Escape is the same. */
export function Sheet({
  title,
  keep,
  onClose,
  action,
  children,
}: {
  title: string;
  /** What the way out is called, when it isn't "Keep". */
  keep?: string;
  onClose: () => void;
  action?: { label: string; busy?: boolean; onPress: () => void };
  children: ReactNode;
}) {
  const { t } = useSettings();
  const out = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    out.current?.focus();
    const key = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [onClose]);

  return createPortal(
    <div className="assistant-sheet">
      <div role="alertdialog" aria-modal="true" aria-label={title}>
        <h2 className="text-[15px] font-semibold">{title}</h2>
        <p className="text-[12px] leading-[18px] text-text-secondary" aria-live="polite">
          {children}
        </p>
        <div className="mt-1 flex gap-2.5">
          <button ref={out} type="button" className="assistant-wide is-on" onClick={onClose}>
            {keep ?? t("assistant.keep")}
          </button>
          {action && (
            <button
              type="button"
              className="assistant-wide is-on text-negative"
              disabled={action.busy}
              onClick={action.onPress}
            >
              {action.label}
            </button>
          )}
        </div>
      </div>
    </div>,
    document.body,
  );
}

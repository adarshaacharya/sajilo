import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import type { AssistantPart } from "../../../types/api/AssistantPart";
import type { AssistantParts } from "../../../types/api/AssistantParts";

/** One part, or all of them. */
export type Removing = AssistantPart | "everything";

function words(removing: Removing, parts: AssistantParts) {
  const both = parts.have.includes("manVoice") && parts.have.includes("womanVoice");
  switch (removing) {
    case "everything":
      return ["assistant.remove-all-ask", "assistant.remove-all-body"] as const;
    case "understands":
      return ["assistant.remove-all-ask", "assistant.remove-first-body"] as const;
    case "hears":
      return ["assistant.remove-hearing-ask", "assistant.remove-hearing-body"] as const;
    case "manVoice":
    case "womanVoice":
      if (!both) return ["assistant.remove-voice-ask", "assistant.remove-voice-body"] as const;
      return [
        removing === "manVoice" ? "assistant.remove-man-ask" : "assistant.remove-woman-ask",
        "assistant.download-again",
      ] as const;
  }
}

const CHOICE =
  "min-h-9 w-full rounded-lg border border-control-border bg-surface-hover px-3.5 text-[13px] font-medium hover:border-text-muted";

/** Asks before anything is removed, and says what stops working. */
export function RemoveSheet({
  parts,
  removing,
  onClose,
}: {
  parts: AssistantParts;
  removing: Removing;
  onClose: () => void;
}) {
  const { t } = useSettings();
  const [failed, setFailed] = useState(false);
  const keep = useRef<HTMLButtonElement>(null);
  const [title, body] = words(removing, parts);

  useEffect(() => {
    keep.current?.focus();
    const key = (event: KeyboardEvent) => {
      if (event.key !== "Escape") return;
      event.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [onClose]);

  const remove = () => {
    // Nothing works without understanding, so removing it removes all.
    api
      .assistantPartsRemove(removing === "everything" ? "understands" : removing)
      .then(onClose)
      .catch(() => setFailed(true));
  };

  return createPortal(
    <div className="fixed inset-0 z-80 flex items-end bg-black/55">
      <div
        role="alertdialog"
        aria-modal="true"
        aria-label={t(title)}
        className="flex w-full flex-col gap-3 rounded-t-[18px] border-t border-control-border bg-surface px-5 pt-6 pb-5"
      >
        <h2 className="text-[15px] font-semibold">{t(title)}</h2>
        <p className="text-[12px] leading-[18px] text-text-secondary">
          {t(failed ? "assistant.failed" : body)}
        </p>
        <div className="mt-1 flex gap-2.5">
          <button ref={keep} type="button" className={`text-text ${CHOICE}`} onClick={onClose}>
            {t("assistant.keep")}
          </button>
          <button type="button" className={`text-negative ${CHOICE}`} onClick={remove}>
            {t("assistant.remove")}
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}

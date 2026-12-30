import { createContext, useContext, useEffect, useState } from "react";
import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { KEY_LABELS, useKey } from "../_lib/keys";

/** Whether there is one answer on the screen. The key copies that one; among
 * several there is no telling which was meant. */
export const Alone = createContext(true);

const SHOWN_MS = 1600;

/** Copies `text`, and shows a tick once it really is copied. */
export function Copy({ text, alone = true }: { text: string; alone?: boolean }) {
  const { t } = useSettings();
  const [copied, setCopied] = useState(0);
  const only = useContext(Alone) && alone;
  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(0), SHOWN_MS);
    return () => window.clearTimeout(timer);
  }, [copied]);
  const copy = () => {
    navigator.clipboard
      .writeText(text)
      .then(() => {
        setCopied(performance.now());
        void api.assistantUsed().catch(() => {});
      })
      .catch(() => setCopied(0));
  };
  useKey("copy", copy, only);
  const label = t("assistant.copy").replace("{text}", text);
  return (
    <button
      type="button"
      className={`inline-flex size-7 shrink-0 items-center justify-center rounded-md transition-colors duration-120 hover:bg-surface-hover in-data-example:hidden ${copied ? "text-positive" : "text-text-muted hover:text-text"}`}
      onClick={copy}
      aria-label={label}
      title={only ? `${label} (${KEY_LABELS.copy})` : label}
    >
      <Icon name={copied ? "checkmark" : "copy"} className="size-4" />
      <span className="sr-only" role="status">
        {copied ? t("assistant.copied") : ""}
      </span>
    </button>
  );
}

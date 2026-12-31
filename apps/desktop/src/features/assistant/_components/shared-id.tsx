import { useEffect, useState } from "react";
import { api } from "../../../shared/lib/ipc";
import { useWords } from "../_lib/use-words";

const SHOWN_MS = 1600;

/** The id this computer's questions are shared under, to copy into a mail that
 * asks for them to be deleted. Without the assistant it is only of use to
 * someone who had it and shared something. */
export function SharedId({ has }: { has: boolean }) {
  const { t } = useWords();
  const [id, setId] = useState<string | null>();
  const [copied, setCopied] = useState(0);
  useEffect(() => {
    api
      .assistantSharedId()
      .then(setId)
      .catch(() => {});
  }, []);
  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(0), SHOWN_MS);
    return () => window.clearTimeout(timer);
  }, [copied]);
  if (id === undefined || !(id || has)) return null;
  const copy = (id: string) =>
    navigator.clipboard
      .writeText(id)
      .then(() => setCopied(performance.now()))
      .catch(() => setCopied(0));
  return (
    <div className="surface-card flex items-center justify-between gap-3 p-2.5">
      <div className="min-w-0">
        <p className="text-[12px] text-text">{t("assistant.shared")}</p>
        <p className="mt-0.5 select-text text-[10px] text-text-muted leading-snug">
          {t(id ? "assistant.shared-hint" : "assistant.shared-none")}
        </p>
      </div>
      {id && (
        <button
          type="button"
          onClick={() => void copy(id)}
          className={`min-h-7 shrink-0 rounded-md border border-control-border px-2.5 text-[11px] transition-colors duration-120 hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-accent-mark ${copied ? "text-positive" : "text-text"}`}
        >
          {t(copied ? "assistant.copied" : "assistant.shared-copy")}
        </button>
      )}
      <span className="sr-only" role="status">
        {copied ? t("assistant.copied") : ""}
      </span>
    </div>
  );
}

import { Icon } from "../../shared/components/icon";
import { digits } from "../../shared/lib/numerals";
import type { AssistantParts } from "../../types/api/AssistantParts";
import { DOWNLOAD_NOTES, ProgressLine } from "./_components/download-progress";
import { isAbsent, isComing } from "./_lib/use-parts";
import { useWords } from "./_lib/use-words";

/**
 * The assistant on the last page of the welcome: how far its download is,
 * which goes on without that page, or where to get it for whoever said not
 * now. Its mark is the one in the header, so that it is known there.
 */
export function AssistantStatus({ parts }: { parts: AssistantParts }) {
  const { t, numerals } = useWords();
  const coming = isComing(parts);
  const absent = isAbsent(parts);
  // Whoever has asked it something knows it already.
  if (!coming && !absent && !parts.first) return null;
  const says = absent
    ? "assistant.get-later"
    : !coming
      ? "assistant.ask-first"
      : parts.have.includes("understands")
        ? "assistant.can-type"
        : (DOWNLOAD_NOTES[parts.download] ?? "assistant.downloading");
  return (
    <div className="flex items-start gap-3 rounded-[12px] bg-surface p-3">
      <span className="welcome__mini-badge">
        <Icon name="ask" className="size-3.5" />
      </span>
      <div className="min-w-0 flex-1">
        <span className="block text-[12px] font-semibold">{t("assistant.name")}</span>
        <span className="mt-0.5 flex gap-2 text-[11px] leading-snug text-text-secondary">
          <span className="min-w-0 flex-1">{t(says)}</span>
          {coming && <span className="tabular-nums">{digits(parts.percent, numerals)}%</span>}
        </span>
        {coming && (
          <div className="mt-2">
            <ProgressLine
              label={t("assistant.downloads")}
              percent={parts.percent}
              moves={parts.download === "running"}
              thick
            />
          </div>
        )}
      </div>
    </div>
  );
}

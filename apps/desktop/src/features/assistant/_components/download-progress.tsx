import { useSettings } from "../../../shared/context/settings-context";
import type { AssistantDownload } from "../../../types/api/AssistantDownload";
import type { AssistantParts } from "../../../types/api/AssistantParts";

/** What is said of a download that stands still. */
export const DOWNLOAD_NOTES = {
  paused: "assistant.paused",
  failed: "assistant.stopped",
  offline: "assistant.offline",
} as const satisfies Partial<Record<AssistantDownload, string>> as Partial<
  Record<AssistantDownload, "assistant.paused" | "assistant.stopped" | "assistant.offline">
>;

/** One bar for everything on its way, fainter while it stands still. */
export function DownloadBar({ parts }: { parts: AssistantParts }) {
  const { t } = useSettings();
  return (
    <div
      role="progressbar"
      aria-label={t("assistant.downloads")}
      aria-valuenow={parts.percent}
      aria-valuemin={0}
      aria-valuemax={100}
      className="assistant-bar"
    >
      <div
        className={parts.download === "running" ? "" : "assistant-bar--still"}
        style={{ width: `${parts.percent}%` }}
      />
    </div>
  );
}

import { useSettings } from "../../../shared/context/settings-context";
import type { AssistantParts } from "../../../types/api/AssistantParts";

/** One bar for everything on its way; grey while it stands still. */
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

/** How it is going, in one sentence. */
export function useDownloadNote(parts: AssistantParts): string {
  const { t } = useSettings();
  switch (parts.download) {
    case "offline":
      return t("assistant.offline");
    case "paused":
      return t("assistant.paused");
    case "failed":
      return t("assistant.stopped");
    default:
      return t(
        parts.have.includes("understands") ? "assistant.typing-ready" : "assistant.downloading",
      );
  }
}

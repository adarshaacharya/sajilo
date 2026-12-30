import type { AssistantDownload } from "../../../types/api/AssistantDownload";

/** What is said of a download that stands still. */
export const DOWNLOAD_NOTES = {
  paused: "assistant.paused",
  failed: "assistant.stopped",
  offline: "assistant.offline",
} as const satisfies Partial<Record<AssistantDownload, string>> as Partial<
  Record<AssistantDownload, "assistant.paused" | "assistant.stopped" | "assistant.offline">
>;

/** How far a download is, fainter while it stands still. Without a label it
 * only repeats what is written beside it. */
export function ProgressLine({
  label,
  percent,
  moves,
  thick,
}: {
  label?: string;
  percent: number;
  moves: boolean;
  thick?: boolean;
}) {
  const height = thick ? "h-1 rounded-[2px]" : "h-0.5";
  return (
    <div
      {...(label
        ? {
            role: "progressbar",
            "aria-label": label,
            "aria-valuenow": percent,
            "aria-valuemin": 0,
            "aria-valuemax": 100,
          }
        : { "aria-hidden": true })}
      className={`w-full bg-divider ${height}`}
    >
      <div
        className={`transition-[width] duration-200 ease-linear ${height} ${moves ? "bg-text/55" : "bg-text-muted"}`}
        style={{ width: `${percent}%` }}
      />
    </div>
  );
}

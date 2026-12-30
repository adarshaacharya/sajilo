import { useSettings } from "../../../shared/context/settings-context";
import { digits } from "../../../shared/lib/numerals";
import type { AssistantPart } from "../../../types/api/AssistantPart";
import { isBusy, type PartsControl } from "../_lib/use-parts";
import { useWords } from "../_lib/use-words";

/** A row on the assistant's cards. */
export const ROW = "flex min-h-[34px] w-full items-center gap-2.5 px-2.5 text-[12px]";

/** How far a part on its way is: its own percent, or that it comes later. */
export function PartProgress({ control, part }: { control: PartsControl; part: AssistantPart }) {
  const { t, numerals } = useWords();
  const { queue, partPercent } = control.parts;
  if (!queue.includes(part)) return null;
  return (
    <span className="tabular-nums text-text-secondary">
      {queue[0] === part ? `${digits(partPercent, numerals)}%` : t("assistant.queued")}
    </span>
  );
}

/**
 * Every part by what it does, each to be downloaded or removed on its own. A
 * second voice gets a row of its own.
 */
export function PartList({
  control,
  onRemove,
}: {
  control: PartsControl;
  onRemove: (part: AssistantPart) => void;
}) {
  const { t } = useSettings();
  const { parts } = control;
  const both = parts.have.includes("manVoice") && parts.have.includes("womanVoice");
  // Only what was asked aloud is answered aloud: a voice alone is never heard.
  const hears = parts.have.includes("hears") || parts.queue.includes("hears");
  const rows: { part: AssistantPart; label: string }[] = [
    { part: "understands", label: t("assistant.understands") },
    { part: "hears", label: t("assistant.hears") },
    ...(both
      ? [
          { part: "manVoice" as const, label: t("assistant.man-voice") },
          { part: "womanVoice" as const, label: t("assistant.woman-voice") },
        ]
      : hears || parts.have.includes(parts.voice)
        ? [{ part: parts.voice, label: t("assistant.speaks") }]
        : []),
  ];
  return (
    <ul>
      {rows.map(({ part, label }) => {
        const here = parts.have.includes(part);
        return (
          <li key={part} className={`border-t border-divider ${ROW}`}>
            <span className="min-w-0 flex-1">{label}</span>
            <PartProgress control={control} part={part} />
            {!here && !parts.queue.includes(part) && (
              <button
                type="button"
                className="settings-btn"
                aria-label={`${t("assistant.get")}: ${label}`}
                onClick={() => control.get(part)}
              >
                {t("assistant.get")}
              </button>
            )}
            {here && !isBusy(parts) && (
              <button
                type="button"
                className="settings-btn"
                aria-label={`${t("assistant.remove")}: ${label}`}
                onClick={() => onRemove(part)}
              >
                {t("assistant.remove")}
              </button>
            )}
          </li>
        );
      })}
    </ul>
  );
}

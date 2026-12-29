import { useSettings } from "../../../shared/context/settings-context";
import { digits } from "../../../shared/lib/numerals";
import type { AssistantPart } from "../../../types/api/AssistantPart";
import { isBusy, type PartsControl } from "../_lib/use-parts";

/** How far a part on its way is: its own percent, or that it comes later. */
export function PartProgress({ control, part }: { control: PartsControl; part: AssistantPart }) {
  const { t, numerals } = useSettings();
  const { queue, partPercent } = control.parts;
  if (!queue.includes(part)) return null;
  return (
    <span className="text-[14px] tabular-nums text-accent">
      {queue[0] === part ? `${digits(partPercent, numerals)}%` : t("assistant.queued")}
    </span>
  );
}

/**
 * Every part by what it does, each to be downloaded, or with `onRemove`
 * removed, on its own. A second voice gets a row of its own.
 */
export function PartList({
  control,
  onRemove,
}: {
  control: PartsControl;
  onRemove?: (part: AssistantPart) => void;
}) {
  const { t } = useSettings();
  const { parts } = control;
  const both = parts.have.includes("manVoice") && parts.have.includes("womanVoice");
  const rows: { part: AssistantPart; label: string }[] = [
    { part: "understands", label: t("assistant.understands") },
    { part: "hears", label: t("assistant.hears") },
    ...(both
      ? [
          { part: "manVoice" as const, label: t("assistant.man") },
          { part: "womanVoice" as const, label: t("assistant.woman") },
        ]
      : [{ part: parts.voice, label: t("assistant.speaks") }]),
  ];
  return (
    <ul>
      {rows.map(({ part, label }) => {
        const here = parts.have.includes(part);
        return (
          <li key={part} className="assistant-part">
            <span className="min-w-0 flex-1">{label}</span>
            <PartProgress control={control} part={part} />
            {!here && !parts.queue.includes(part) && (
              <button
                type="button"
                className="assistant__btn"
                aria-label={`${t("assistant.get")}: ${label}`}
                onClick={() => control.get(part)}
              >
                {t("assistant.get")}
              </button>
            )}
            {here && onRemove && !isBusy(parts) && (
              <button
                type="button"
                className="assistant__btn"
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

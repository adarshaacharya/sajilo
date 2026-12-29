import { useState } from "react";
import { Icon } from "../../shared/components/icon";
import { ShortcutField } from "../../shared/components/shortcut-field";
import { useSettings } from "../../shared/context/settings-context";
import { useAssistant } from "../../shared/lib/assistant";
import { api } from "../../shared/lib/ipc";
import type { AssistantPart } from "../../types/api/AssistantPart";
import { SettingsSection } from "../settings/_components/settings-section";
import { Agree } from "./_components/agree";
import { DownloadBar, useDownloadNote } from "./_components/download-progress";
import { PartList, PartProgress } from "./_components/part-list";
import { RemoveSheet, type Removing } from "./_components/remove-sheet";
import { sizeText } from "./_lib/size-text";
import { isBusy, type PartsControl, useParts } from "./_lib/use-parts";

const VOICES = [
  { part: "manVoice", label: "assistant.man" },
  { part: "womanVoice", label: "assistant.woman" },
] as const;

/** Settings › Ask Sajilo: the download, the voice, the shortcut, and what is
 * on this computer. */
export function AssistantSettings() {
  const { t } = useSettings();
  const control = useParts();
  const build = useAssistant()?.build;
  const [removing, setRemoving] = useState<Removing | null>(null);
  if (!control) return null;
  const { have } = control.parts;
  return (
    <div className="space-y-3">
      <Download control={control} />
      {(have.includes("manVoice") || have.includes("womanVoice")) && <Voices control={control} />}
      {have.includes("understands") && (
        <SettingsSection title={t("settings.ask-shortcut")}>
          <ShortcutField
            target="assistant"
            hint={t("settings.ask-hint")}
            wayland={t("settings.ask-wayland")}
          />
        </SettingsSection>
      )}
      <Downloads control={control} onRemove={setRemoving} />
      {removing && (
        <RemoveSheet parts={control.parts} removing={removing} onClose={() => setRemoving(null)} />
      )}
      {build && (
        <p className="text-center text-[12px] text-text-muted">
          {t("assistant.build").replace("{build}", build)}
        </p>
      )}
    </div>
  );
}

/** What is left to download, or how it is going. Nothing once all is here. */
function Download({ control }: { control: PartsControl }) {
  const { t, numerals } = useSettings();
  const { parts } = control;
  const note = useDownloadNote(parts);
  const stopped = parts.download === "paused" || parts.download === "failed";

  // A second voice shows its progress on its own row.
  if (parts.complete && !stopped && parts.download !== "offline") return null;

  if (isBusy(parts))
    return (
      <div className="surface-card flex flex-col gap-3 p-4">
        <DownloadBar parts={parts} />
        <div className="flex items-center gap-3">
          <p className="flex-1 text-[14px] leading-5 text-text-secondary" aria-live="polite">
            {note}
          </p>
          <button
            type="button"
            className="assistant__btn"
            onClick={() =>
              void (stopped ? api.assistantPartsResume() : api.assistantPartsPause()).catch(
                () => {},
              )
            }
          >
            {t(
              parts.download === "failed"
                ? "assistant.try-again"
                : stopped
                  ? "assistant.resume"
                  : "assistant.pause",
            )}
          </button>
        </div>
        {stopped && (
          <button
            type="button"
            className="assistant-quiet self-center"
            onClick={() => void api.assistantPartsCancel().catch(() => {})}
          >
            {t("assistant.cancel-download")}
          </button>
        )}
      </div>
    );

  if (parts.complete) return null;
  const full = parts.download === "noSpace";
  return (
    <div className="flex flex-col gap-2">
      {full ? (
        <p className="text-[14px] leading-5 text-text-secondary">
          {t("assistant.no-space")}.{" "}
          {t("assistant.no-space-body").replace("{size}", sizeText(parts.shortMb ?? 0, numerals))}
        </p>
      ) : (
        <>
          {!parts.have.includes("understands") && (
            <p className="px-0.5 text-[14px] leading-5 text-text-secondary">
              {t("assistant.talk-body")}
            </p>
          )}
          <Agree control={control} />
        </>
      )}
      <button
        type="button"
        className={`assistant-wide${control.agreed ? " assistant-wide--main" : ""}`}
        onClick={() => control.get(null)}
      >
        {t(
          full
            ? "assistant.try-again"
            : parts.have.includes("understands")
              ? "assistant.download-rest"
              : "assistant.download",
        )}
      </button>
    </div>
  );
}

function Voices({ control }: { control: PartsControl }) {
  const { t } = useSettings();
  const { parts } = control;
  const busy = isBusy(parts);
  // While the other voice is on its way, the one that is here still speaks.
  const speaking = parts.have.includes(parts.voice)
    ? parts.voice
    : VOICES.find(({ part }) => parts.have.includes(part))?.part;
  return (
    <ul className="surface-card px-3.5">
      {VOICES.map(({ part, label }) => {
        const here = parts.have.includes(part);
        return (
          <li key={part} className="assistant-part">
            <span className="min-w-0 flex-1">{t(label)}</span>
            <PartProgress control={control} part={part} />
            {speaking === part && (
              <span role="img" aria-label={t("assistant.in-use")} className="text-accent-mark">
                <Icon name="checkmark" className="size-4" />
              </span>
            )}
            {speaking !== part && (here || !busy) && (
              <button
                type="button"
                className="assistant__btn"
                onClick={() =>
                  here ? void api.assistantVoice(part).catch(() => {}) : control.get(part)
                }
              >
                {t(here ? "assistant.use" : "assistant.voice-download")}
              </button>
            )}
          </li>
        );
      })}
    </ul>
  );
}

function Downloads({
  control,
  onRemove,
}: {
  control: PartsControl;
  onRemove: (removing: Removing) => void;
}) {
  const { t, numerals } = useSettings();
  const [open, setOpen] = useState(false);
  const { parts } = control;
  return (
    <div className="surface-card px-3.5">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className="assistant-part w-full text-left"
      >
        <span className="flex-1">{t("assistant.downloads")}</span>
        <span className="text-[13px] text-text-muted">
          {parts.have.length > 0 ? sizeText(parts.onDiskMb, numerals) : t("assistant.nothing-here")}
        </span>
        <Icon
          name={open ? "chevronUp" : "chevronDown"}
          className="size-3.5 shrink-0 text-text-muted"
        />
      </button>
      {open && (
        <>
          <PartList control={control} onRemove={(part: AssistantPart) => onRemove(part)} />
          {parts.have.length > 0 && !isBusy(parts) && (
            <button
              type="button"
              className="assistant-quiet mx-auto block text-negative"
              onClick={() => onRemove("everything")}
            >
              {t("assistant.remove-all")}
            </button>
          )}
        </>
      )}
    </div>
  );
}

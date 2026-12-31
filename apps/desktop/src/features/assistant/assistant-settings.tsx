import { useState } from "react";
import { Icon } from "../../shared/components/icon";
import { ShortcutField } from "../../shared/components/shortcut-field";
import { Toggle } from "../../shared/components/toggle";
import { useSettings } from "../../shared/context/settings-context";
import { useAssistant } from "../../shared/lib/assistant";
import { api } from "../../shared/lib/ipc";
import type { AssistantPart } from "../../types/api/AssistantPart";
import { SettingsSection } from "../settings/_components/settings-section";
import { PartList, ROW } from "./_components/part-list";
import { PoweredBy } from "./_components/powered-by";
import { QuietButton } from "./_components/quiet-button";
import { RemoveSheet, type Removing } from "./_components/remove-sheet";
import { SharedId } from "./_components/shared-id";
import { UpdateCard } from "./_components/update-card";
import { Voices } from "./_components/voices";
import { sizeText } from "./_lib/size-text";
import { isBusy, isComing, type PartsControl, useParts } from "./_lib/use-parts";
import { useWords } from "./_lib/use-words";
import { AssistantSetup, OnItsWay, TheRest } from "./assistant-setup";

/** Settings › Sajilo Assistant: meeting it, until something was asked, and after
 * that the voice, the shortcut, and what is on this computer. */
export function AssistantSettings() {
  const { t } = useSettings();
  const control = useParts();
  const build = useAssistant()?.build;
  const [removing, setRemoving] = useState<Removing | null>(null);
  if (!control) return null;
  const { have, first, englishLetters: english } = control.parts;
  const types = have.includes("understands");
  const meets = first || !types;
  const coming = isComing(control.parts);
  return (
    <div className={meets ? "flex min-h-full flex-col gap-2.5" : "space-y-2.5"}>
      {meets && (
        <div className="grid grow">
          <AssistantSetup control={control} />
        </div>
      )}
      {!meets && coming && <OnItsWay control={control} />}
      {!coming && <Voices control={control} />}
      {!meets && <TheRest control={control} />}
      {!meets && (
        <SettingsSection title={t("settings.ask-shortcut")}>
          <ShortcutField
            target="assistant"
            hint={t("settings.ask-hint")}
            wayland={t("settings.ask-wayland")}
          />
        </SettingsSection>
      )}
      {!meets && english !== null && (
        <div className="surface-card p-2.5">
          <Toggle
            label={t("assistant.english-letters")}
            note={t("assistant.english-letters-hint")}
            checked={english}
            onChange={(wanted) => void api.assistantEnglishLetters(wanted).catch(() => {})}
          />
        </div>
      )}
      {!coming && <UpdateCard control={control} />}
      {have.length > 0 && <Downloads control={control} onRemove={setRemoving} />}
      <SharedId has={types} />
      {removing && (
        <RemoveSheet parts={control.parts} removing={removing} onClose={() => setRemoving(null)} />
      )}
      {!meets && <PoweredBy />}
      {build && (
        <p className="text-center text-[11px] text-text-muted">
          {t("assistant.build").replace("{build}", build)}
        </p>
      )}
    </div>
  );
}

function Downloads({
  control,
  onRemove,
}: {
  control: PartsControl;
  onRemove: (removing: Removing) => void;
}) {
  const { t, numerals } = useWords();
  const [open, setOpen] = useState(false);
  const { parts } = control;
  return (
    <div className="surface-card overflow-hidden">
      <button
        type="button"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className={`text-left hover:bg-surface-hover focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-accent-mark ${ROW}`}
      >
        <span className="flex-1">
          {t("assistant.downloads")}
          {parts.version && (
            <span className="ml-1.5 text-text-muted">
              {t("assistant.version").replace("{version}", parts.version)}
            </span>
          )}
        </span>
        <span className="text-text-muted">{sizeText(parts.onDiskMb, numerals)}</span>
        <Icon
          name={open ? "chevronUp" : "chevronDown"}
          className="size-3 shrink-0 text-text-muted"
        />
      </button>
      {open && (
        <>
          <PartList control={control} onRemove={(part: AssistantPart) => onRemove(part)} />
          <div className="border-t border-divider p-2.5">
            <Toggle
              label={t("assistant.updates-itself")}
              note={t("assistant.updates-itself-hint")}
              checked={parts.updatesItself}
              onChange={(itself) => void api.assistantUpdatesItself(itself).catch(() => {})}
            />
          </div>
          {!isBusy(parts) && (
            <QuietButton
              className="mx-auto mb-1 block text-negative"
              onClick={() => onRemove("everything")}
            >
              {t("assistant.remove-all")}
            </QuietButton>
          )}
        </>
      )}
    </div>
  );
}

import { useState } from "react";
import { Icon } from "../../shared/components/icon";
import { ShortcutField } from "../../shared/components/shortcut-field";
import { useSettings } from "../../shared/context/settings-context";
import { useAssistant } from "../../shared/lib/assistant";
import type { AssistantPart } from "../../types/api/AssistantPart";
import { SettingsSection } from "../settings/_components/settings-section";
import { PartList } from "./_components/part-list";
import { RemoveSheet, type Removing } from "./_components/remove-sheet";
import { Voices } from "./_components/voices";
import { sizeText } from "./_lib/size-text";
import { isBusy, isComing, type PartsControl, useParts } from "./_lib/use-parts";
import { useWords } from "./_lib/use-words";
import { AssistantSetup, OnItsWay, TheRest } from "./assistant-setup";

/** Settings › Ask Sajilo: meeting it, until something was asked, and after
 * that the voice, the shortcut, and what is on this computer. */
export function AssistantSettings() {
  const { t } = useSettings();
  const control = useParts();
  const build = useAssistant()?.build;
  const [removing, setRemoving] = useState<Removing | null>(null);
  if (!control) return null;
  const { have, first } = control.parts;
  const types = have.includes("understands");
  const meets = first || !types;
  const coming = isComing(control.parts);
  return (
    <div className={meets ? "h-full space-y-2.5" : "space-y-2.5"}>
      {meets && <AssistantSetup control={control} />}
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
      {have.length > 0 && <Downloads control={control} onRemove={setRemoving} />}
      {removing && (
        <RemoveSheet parts={control.parts} removing={removing} onClose={() => setRemoving(null)} />
      )}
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
        className="assistant-row assistant-row--press text-left"
      >
        <span className="flex-1">{t("assistant.downloads")}</span>
        <span className="text-text-muted">{sizeText(parts.onDiskMb, numerals)}</span>
        <Icon
          name={open ? "chevronUp" : "chevronDown"}
          className="size-3 shrink-0 text-text-muted"
        />
      </button>
      {open && (
        <>
          <PartList control={control} onRemove={(part: AssistantPart) => onRemove(part)} />
          {!isBusy(parts) && (
            <button
              type="button"
              className="assistant-quiet mx-auto mb-1 block text-negative"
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

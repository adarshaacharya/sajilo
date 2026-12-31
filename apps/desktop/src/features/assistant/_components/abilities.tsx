import { Icon, type IconName } from "../../../shared/components/icon";
import { SwitchVisual } from "../../../shared/components/switch";
import type { AssistantPart } from "../../../types/api/AssistantPart";
import type { AssistantToGet } from "../../../types/api/AssistantToGet";
import { useWords } from "../_lib/use-words";

/** What the first download is for. Typing comes with every one. */
export interface Abilities {
  speaking: boolean;
  /** Only what was asked aloud is answered aloud, so never without speaking. */
  answers: boolean;
}

export const EVERYTHING: Abilities = { speaking: true, answers: true };

/** What to ask for: each part brings along what it needs, and null is all. */
export function partFor({ speaking, answers }: Abilities): AssistantPart | null {
  if (!speaking) return "understands";
  return answers ? null : "hears";
}

/** How much that downloads, in megabytes. */
export function sizeFor({ speaking, answers }: Abilities, toGet: AssistantToGet): number | null {
  if (!speaking) return toGet.typing;
  return answers ? toGet.everything : toGet.speaking;
}

/** What it can do, each to be left out, in the words of whoever will use it
 * and not of what is downloaded for it. */
export function AbilityChoice({
  abilities,
  onChange,
}: {
  abilities: Abilities;
  onChange: (abilities: Abilities) => void;
}) {
  const { t } = useWords();
  const { speaking, answers } = abilities;
  return (
    <div className="surface-card divide-y divide-divider overflow-hidden">
      <div className={ROW}>
        <Words
          icon="keyboard"
          label={t("assistant.skill-type")}
          note={t("assistant.skill-type-note")}
        />
        <Icon name="checkmark" className="mr-2.5 size-3.5 shrink-0 text-text-muted" />
      </div>
      <Ability
        icon="mic"
        label={t("assistant.skill-speak")}
        note={t("assistant.skill-speak-note")}
        on={speaking}
        onChange={(on) => onChange({ speaking: on, answers: on })}
      />
      <Ability
        icon="speaker"
        label={t("assistant.skill-answer")}
        note={t("assistant.skill-answer-note")}
        on={answers}
        // Turned on alone it would never be heard, so it brings speaking along.
        onChange={(on) => onChange({ speaking: speaking || on, answers: on })}
      />
    </div>
  );
}

const ROW = "flex min-h-14 w-full items-center gap-3 px-3 py-2 text-left";

function Ability({
  icon,
  label,
  note,
  on,
  onChange,
}: {
  icon: IconName;
  label: string;
  note: string;
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={on}
      onClick={() => onChange(!on)}
      className={`hover:bg-surface-hover focus-visible:-outline-offset-2! ${ROW}`}
    >
      <Words icon={icon} label={label} note={note} />
      <SwitchVisual checked={on} />
    </button>
  );
}

function Words({ icon, label, note }: { icon: IconName; label: string; note: string }) {
  return (
    <>
      <Icon name={icon} className="size-4 shrink-0 text-text-secondary" />
      <span className="min-w-0 flex-1">
        <span className="block text-[13px] leading-5 font-medium">{label}</span>
        <span className="block text-[11px] leading-4 text-text-muted">{note}</span>
      </span>
    </>
  );
}

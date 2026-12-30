import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import type { AssistantPart } from "../../../types/api/AssistantPart";
import { isBusy, type PartsControl } from "../_lib/use-parts";
import { PartProgress } from "./part-list";

const VOICES = [
  { part: "manVoice", label: "assistant.a-man" },
  { part: "womanVoice", label: "assistant.a-woman" },
] as const satisfies readonly { part: AssistantPart; label: string }[];

/** Who reads the answers out. Until the voice has arrived the other one can
 * take its place; after that it is a download of its own. */
export function Voices({ control }: { control: PartsControl }) {
  const { t } = useSettings();
  const { have, queue, voice } = control.parts;
  const here = VOICES.filter(({ part }) => have.includes(part));
  const coming = VOICES.some(({ part }) => queue.includes(part));
  if (here.length === 0 && !coming) return null;
  // While the other voice is on its way, the one that is here still speaks.
  const speaking = here.length === 0 || have.includes(voice) ? voice : here[0]?.part;
  return (
    <section className="surface-card overflow-hidden">
      <h2 className="assistant-head">{t("assistant.who-answers")}</h2>
      <div role="radiogroup" aria-label={t("assistant.who-answers")}>
        {VOICES.map(({ part, label }) => {
          const chosen = speaking === part;
          const downloads = here.length > 0 && !have.includes(part) && !queue.includes(part);
          const change = () =>
            downloads ? control.get(part) : void api.assistantVoice(part).catch(() => {});
          return (
            // biome-ignore lint/a11y/useSemanticElements: a whole row is pressed, not a small circle
            <button
              key={part}
              type="button"
              role="radio"
              aria-checked={chosen}
              className="assistant-row assistant-row--press"
              disabled={downloads && isBusy(control.parts)}
              onClick={() => !chosen && change()}
            >
              <span className="grid w-3.5 place-items-center">
                {chosen && <Icon name="checkmark" className="size-3" />}
              </span>
              <span className="min-w-0 flex-1 text-left">{t(label)}</span>
              {here.length > 0 && <PartProgress control={control} part={part} />}
              {downloads && (
                <span className="text-text-muted">{t("assistant.voice-download")}</span>
              )}
            </button>
          );
        })}
      </div>
    </section>
  );
}

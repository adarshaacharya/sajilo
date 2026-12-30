import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import type { AssistantPart } from "../../../types/api/AssistantPart";
import { isBusy, type PartsControl } from "../_lib/use-parts";
import { HAS_SAMPLES, type Speaker, useSample } from "../_lib/use-sample";
import { Face } from "./face";
import { RINGS } from "./note";
import { PartProgress } from "./part-list";

const VOICES = [
  { part: "manVoice", label: "assistant.a-man", speaker: "man" },
  { part: "womanVoice", label: "assistant.a-woman", speaker: "woman" },
] as const satisfies readonly {
  part: AssistantPart;
  label: string;
  speaker: Speaker;
}[];

/** Who reads the answers out; pressing one also lets it be heard. Until the
 * voice has arrived the other one can take its place; after that it is a
 * download of its own, with a button of its own: hearing it isn't asking for
 * it. */
export function Voices({ control }: { control: PartsControl }) {
  const { t } = useSettings();
  const { heard, play } = useSample();
  const { have, queue, voice } = control.parts;
  const here = VOICES.filter(({ part }) => have.includes(part));
  const coming = VOICES.some(({ part }) => queue.includes(part));
  if (here.length === 0 && !coming) return null;
  // While the other voice is on its way, the one that is here still speaks.
  const speaking = here.length === 0 || have.includes(voice) ? voice : here[0]?.part;
  return (
    <section className={`mb-3.5 ${RINGS}`}>
      <h2 className="mb-2 text-center text-[12px] text-text-secondary">
        {t(HAS_SAMPLES ? "assistant.who-answers-hear" : "assistant.who-answers")}
      </h2>
      <div
        role="radiogroup"
        aria-label={t("assistant.who-answers")}
        className="grid grid-cols-2 gap-2"
      >
        {VOICES.map(({ part, label, speaker }) => {
          const chosen = speaking === part;
          const downloads = here.length > 0 && !have.includes(part) && !queue.includes(part);
          const press = () => {
            play(speaker);
            if (!chosen && !downloads) void api.assistantVoice(part).catch(() => {});
          };
          return (
            <div
              key={part}
              className={`flex h-12 min-w-0 items-center overflow-hidden rounded-[11px] border hover:border-control-border ${chosen ? "border-control-border bg-surface-hover text-text" : "border-border text-text-secondary"}`}
            >
              {/* biome-ignore lint/a11y/useSemanticElements: all of it is pressed, not a small circle */}
              <button
                type="button"
                role="radio"
                aria-checked={chosen}
                disabled={downloads && !HAS_SAMPLES}
                onClick={press}
                className="flex h-full min-w-0 flex-1 items-center gap-[9px] rounded-[inherit] pr-3 pl-2 text-[13px] font-medium focus-visible:-outline-offset-2!"
              >
                <Face speaker={speaker} />
                <span className="min-w-0 flex-1 truncate text-left">{t(label)}</span>
                {here.length > 0 && <PartProgress control={control} part={part} />}
                {heard === speaker ? (
                  <span className="assistant__talk" aria-hidden="true">
                    <i />
                    <i />
                    <i />
                  </span>
                ) : (
                  HAS_SAMPLES && !downloads && <Icon name="play" className="size-2.5 shrink-0" />
                )}
              </button>
              {downloads && (
                <button
                  type="button"
                  className="settings-btn mr-2 shrink-0"
                  aria-label={`${t("assistant.voice-download")}: ${t(label)}`}
                  disabled={isBusy(control.parts)}
                  onClick={() => control.get(part)}
                >
                  {t("assistant.get")}
                </button>
              )}
            </div>
          );
        })}
      </div>
    </section>
  );
}

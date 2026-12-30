import useSWR from "swr";
import { Icon } from "../../../shared/components/icon";
import { api } from "../../../shared/lib/ipc";
import { useNepalDay } from "../../../shared/lib/nepal-day";
import { timeTitle } from "../_lib/day-text";
import { useExamples } from "../_lib/use-examples";
import { useStage } from "../_lib/use-stage";
import { useWords } from "../_lib/use-words";
import { DayAnswer } from "./answers";
import { ContactAnswer } from "./contact-answer";
import { Wave } from "./listening";
import { NepseAnswer } from "./market-answer";

const FIVE = { hour: 17, minute: 0 };

/**
 * The assistant at work, before anybody has it: a request comes as it is
 * said, then its answer, as the window itself would give it, with what is
 * true right now. A name under it plays that one.
 */
export function Stage() {
  const { t } = useWords();
  const day = useNepalDay();
  const { data: today } = useSWR(["assistant-example-day", day], () => api.today());
  const answers = {
    day: { name: t("assistant.show-dates"), shows: today && <DayAnswer date={today.nepali} /> },
    nepse: { name: t("assistant.nepse"), shows: <NepseAnswer /> },
    police: {
      name: t("assistant.show-numbers"),
      shows: (
        <ContactAnswer look={{ kind: "contact", name: "police", said: null, website: false }} />
      ),
    },
  };
  const scenes = [
    // One without an answer right now would be a poor advertisement.
    ...useExamples()
      .filter(({ gets }) => gets)
      .map(({ id, asks }) => ({ id, asks, ...answers[id] })),
    { id: "plan", asks: t("assistant.example-plan"), name: t("assistant.show-reminders") } as const,
  ];
  const { at, said, step, pressed, saved, loudness, show } = useStage(
    scenes.map(({ asks }) => asks),
  );
  const scene = scenes[at];
  if (!scene) return null;
  const words = scene.asks.split(" ").slice(0, said);
  const listens = step === "listening";
  const card = scene.id === "plan" && step === "answered" && !saved;
  return (
    <div>
      <div className="stage">
        <div
          className={`assistant stage__window${step === "answered" ? " is-answered" : ""}`}
          aria-hidden="true"
          inert
        >
          <div className="assistant__bar">
            <p className="assistant__words">
              <span className={step === "thinking" ? "assistant__thinking" : ""}>
                {words.length === 0 ? (
                  <span className="assistant__waiting">{t("assistant.listening")}</span>
                ) : listens ? (
                  words.map((word) => (
                    <span key={`${scene.id}-${word}`}>
                      <span className="assistant__word">{word}</span>{" "}
                    </span>
                  ))
                ) : (
                  scene.asks
                )}
              </span>
            </p>
            {listens && <Wave loudness={loudness} />}
            <span className={`assistant__round${card ? " is-quiet" : ""}`}>
              <Icon name={listens ? "send" : "mic"} className="size-4" />
            </span>
          </div>
          <div className={`stage__more${step === "answered" ? " is-open" : ""}`}>
            <div>
              {step === "answered" && (
                <div key={scene.id} className="assistant__body">
                  {scene.id === "plan" ? <Plan pressed={pressed} saved={saved} /> : scene.shows}
                </div>
              )}
            </div>
          </div>
        </div>
      </div>
      <div className="stage__names">
        {scenes.map(({ id, name, asks }, index) => (
          <button
            key={id}
            type="button"
            aria-pressed={index === at}
            aria-label={`${name}: “${asks}”`}
            onClick={() => show(index)}
          >
            {name}
          </button>
        ))}
      </div>
    </div>
  );
}

/** A reminder asked for, and the yes it waits for: nothing is saved without
 * one, and that is seen here first. */
function Plan({ pressed, saved }: { pressed: boolean; saved: boolean }) {
  const words = useWords();
  const { t } = words;
  const title = t("assistant.show-plan-title");
  const tomorrow = t("relative.tomorrow");
  if (saved)
    return (
      <>
        <p className="assistant__about">{t("assistant.saved").replace("{when}", tomorrow)}</p>
        <p className="assistant__title flex items-center gap-2">
          <Icon name="checkmark" className="size-4 shrink-0 text-positive" />
          {title}
        </p>
        <p className="assistant__note">{t("assistant.reminder-then")}</p>
      </>
    );
  return (
    <>
      <p className="assistant__title">{title}</p>
      <div className="assistant__pills">
        <span className="assistant__pill">
          <Icon name="calendar" className="size-3.5 shrink-0" />
          {tomorrow}
        </span>
        <span className="assistant__pill">
          <Icon name="clock" className="size-3.5 shrink-0" />
          {timeTitle(FIVE, words)}
        </span>
        <span
          className={`assistant__act assistant__act--gold stage__save${pressed ? " is-pressed" : ""}`}
        >
          {t("assistant.save")}
        </span>
      </div>
    </>
  );
}

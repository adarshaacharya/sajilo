import { AnimatePresence, motion } from "motion/react";
import useSWR from "swr";
import { Icon } from "../../../shared/components/icon";
import { api } from "../../../shared/lib/ipc";
import { spring, useMotionEnabled } from "../../../shared/lib/motion";
import { useNepalDay } from "../../../shared/lib/nepal-day";
import { timeTitle } from "../_lib/day-text";
import { type Example, useExamples } from "../_lib/use-examples";
import { useStage } from "../_lib/use-stage";
import { useWords } from "../_lib/use-words";
import { DayAnswer, WorldTimeAnswer } from "./answers";
import { ContactAnswer } from "./contact-answer";
import { Wave } from "./listening";
import { NepseAnswer } from "./market-answer";
import { ACT, GOLD, QUIET, ROUND, TITLE, TONES, WINDOW, WORDS } from "./styles";

const PILL =
  "inline-flex h-[30px] items-center gap-[7px] rounded-[9px] bg-text/8 px-2.5 text-[12px] font-medium whitespace-nowrap";

const FIVE = { hour: 17, minute: 0 };

/**
 * The assistant at work, before anybody has it: a request comes as it is
 * said, then its answer, as the window itself would give it, with what is
 * true right now. One slides away for the next. The dots play one again; they
 * have no names, since a row of names reads as all there is to ask.
 */
export function Stage({ low }: { low?: boolean }) {
  const { t } = useWords();
  const moves = useMotionEnabled();
  const day = useNepalDay();
  const { data: today } = useSWR(["assistant-example-day", day], () => api.today());
  const { data: places } = useSWR("assistant-example-place", () => api.worldPlaces("Qatar"));
  const qatar = places?.[0];
  const known = useExamples();
  // One without an answer right now would be a poor advertisement.
  const asksOf = (which: Example["id"]) => known.find(({ id, gets }) => id === which && gets)?.asks;
  const scenes = [
    {
      id: "day",
      asks: asksOf("day"),
      shows: today && <DayAnswer date={today.nepali} />,
    },
    { id: "nepse", asks: asksOf("nepse"), shows: <NepseAnswer /> },
    { id: "plan", asks: t("assistant.example-plan"), shows: null },
    {
      id: "time",
      asks: qatar && t("assistant.example-time"),
      shows: qatar && <WorldTimeAnswer place={qatar} />,
    },
    {
      id: "police",
      asks: asksOf("police"),
      shows: (
        <ContactAnswer look={{ kind: "contact", name: "police", said: null, website: false }} />
      ),
    },
  ].flatMap(({ asks, ...scene }) => (asks ? [{ ...scene, asks }] : []));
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
      <div className={`flex flex-col justify-center ${low ? "h-40" : "h-44"}`}>
        <AnimatePresence mode="wait" initial={false}>
          <motion.div
            key={scene.id}
            initial={moves ? { opacity: 0, x: 36 } : false}
            animate={{ opacity: 1, x: 0 }}
            exit={moves ? { opacity: 0, x: -36, transition: { duration: 0.16 } } : undefined}
            transition={spring.gentle}
            data-example
            className={`relative rounded-3xl bg-surface shadow-[0_10px_28px_rgb(0_0_0/16%)] ${WINDOW}`}
            aria-hidden="true"
            inert
          >
            <div className="flex shrink-0 items-start gap-2.5 py-[11px] pr-2.5 pl-[15px]">
              <p
                className={`text-[15px] transition-colors duration-250 ${step === "answered" ? "text-text-secondary" : ""} ${WORDS}`}
              >
                <span className={`shrink-0 ${step === "thinking" ? "assistant__thinking" : ""}`}>
                  {words.length === 0 ? (
                    <span className="text-text-muted">{t("assistant.listening")}</span>
                  ) : listens ? (
                    words.map((word) => (
                      <span key={`${scene.id}-${word}`}>
                        <span className="inline-block max-w-full animate-[assistant-word_220ms_ease-out]">
                          {word}
                        </span>{" "}
                      </span>
                    ))
                  ) : (
                    scene.asks
                  )}
                </span>
              </p>
              {listens && <Wave loudness={loudness} />}
              <span className={`${ROUND} ${card ? QUIET : GOLD}`}>
                <Icon name={listens ? "send" : "mic"} className="size-4" />
              </span>
            </div>
            <div
              className={`grid ${step === "answered" ? "grid-rows-[1fr] transition-[grid-template-rows] duration-320 ease-[cubic-bezier(0.2,0.8,0.2,1)] motion-reduce:transition-none" : "grid-rows-[0fr]"}`}
            >
              <div className="min-h-0 overflow-hidden">
                {step === "answered" && (
                  <div
                    key={scene.id}
                    className="animate-[assistant-in_240ms_ease-out_40ms_both] px-[15px] pb-[13px]"
                  >
                    {scene.id === "plan" ? <Plan pressed={pressed} saved={saved} /> : scene.shows}
                  </div>
                )}
              </div>
            </div>
          </motion.div>
        </AnimatePresence>
      </div>
      <div className="mt-2 flex justify-center">
        {scenes.map(({ id, asks }, index) => (
          <button
            key={id}
            type="button"
            aria-pressed={index === at}
            aria-label={asks}
            onClick={() => show(index)}
            // Small to look at, larger to press.
            className="grid h-6 min-w-5 place-items-center before:h-1.5 before:w-1.5 before:rounded-[3px] before:bg-text before:opacity-22 before:transition-[width,opacity] before:duration-220 hover:before:opacity-45 aria-pressed:before:w-4 aria-pressed:before:opacity-75"
          />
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
        <p className="text-text-secondary">{t("assistant.saved").replace("{when}", tomorrow)}</p>
        <p className={`flex items-center gap-2 ${TITLE}`}>
          <Icon name="checkmark" className="size-4 shrink-0 text-positive" />
          {title}
        </p>
        <p className="truncate text-text-muted">{t("assistant.reminder-then")}</p>
      </>
    );
  return (
    <>
      <p className={TITLE}>{title}</p>
      <div className="mt-1.5 flex items-center gap-1.5">
        <span className={PILL}>
          <Icon name="calendar" className="size-3.5 shrink-0" />
          {tomorrow}
        </span>
        <span className={PILL}>
          <Icon name="clock" className="size-3.5 shrink-0" />
          {timeTitle(FIVE, words)}
        </span>
        <span
          className={`${ACT} ${TONES.gold} ml-auto transition duration-120 ${pressed ? "scale-92 brightness-85" : ""}`}
        >
          {t("assistant.save")}
        </span>
      </div>
    </>
  );
}

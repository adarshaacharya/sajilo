import { useEffect, useState } from "react";
import { Equalizer } from "../../../shared/components/equalizer";
import { digits, inDigits } from "../../../shared/lib/numerals";
import { radio, useRadio } from "../../../shared/lib/radio-remote";
import * as stopwatch from "../../../shared/lib/stopwatch";
import type { AssistantDeed } from "../../../types/api/AssistantDeed";
import type { AssistantWatch } from "../../../types/api/AssistantWatch";
import { clockText } from "../../tools/_components/stopwatch-tab";
import { DONE } from "../_lib/found";
import { spoken } from "../_lib/spoken";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { AnswerCard, Nothing } from "./answers";
import { Action, Foot } from "./foot";
import { openPage } from "./page-button";

/** What was done at once, as it goes on: what plays, how loud it is, or the
 * stopwatch running. `onSettled` once there is nothing more to see. */
export function DeedAnswer({ deed, onSettled }: { deed: AssistantDeed; onSettled: () => void }) {
  switch (deed.kind) {
    case "playRadio":
      return <Playing slug={deed.slug} name={deed.name} onSettled={onSettled} />;
    case "stopRadio":
      return <Stopped onSettled={onSettled} />;
    case "radioVolume":
      return <Volume onSettled={onSettled} />;
    case "stopwatch":
      return <Watch action={deed.action} onSettled={onSettled} />;
  }
}

function Playing({ slug, name, onSettled }: { slug: string; name: string; onSettled: () => void }) {
  const { t } = useWords();
  const state = useRadio();
  const mine = state?.nowPlaying?.slug === slug;
  const plays = Boolean(mine && state?.isPlaying && !state.isLoading);
  // It was on, and was stopped again, here or in the popover.
  const [played, setPlayed] = useState(false);
  const off = played && !mine;
  const failed = !off && Boolean(state?.error) && !state?.isLoading;
  useSaid(spoken.playRadio(name), DONE);
  useEffect(() => {
    if (plays) setPlayed(true);
    if (plays || off) onSettled();
  }, [plays, off, onSettled]);
  if (off) return <Stopped onSettled={onSettled} />;
  if (failed) {
    return (
      <>
        <Nothing about={name} text={t("assistant.radio-failed")} />
        <OpenRadio />
      </>
    );
  }
  return (
    <>
      <AnswerCard
        about={t(plays ? "assistant.radio-playing" : "assistant.radio-starting")}
        answer={name}
        copy=""
        aside={<Equalizer isPlaying={plays} />}
        note={(mine && state?.nowPlaying?.frequency) || undefined}
      />
      <Foot>
        <Action label={t("assistant.stop-radio")} icon="stop" onPress={radio.stop} />
      </Foot>
      <OpenRadio />
    </>
  );
}

function Stopped({ onSettled }: { onSettled: () => void }) {
  const { t } = useWords();
  useSaid(spoken.stopRadio, DONE);
  useEffect(onSettled, [onSettled]);
  return (
    <>
      <Nothing about={t("tab.radio")} text={t("assistant.radio-off")} />
      <OpenRadio />
    </>
  );
}

function Volume({ onSettled }: { onSettled: () => void }) {
  const { t, numerals } = useWords();
  const state = useRadio();
  useSaid(state && spoken.done, DONE);
  useEffect(onSettled, [onSettled]);
  const percent = state && Math.round(state.volume * 100);
  return (
    <>
      <AnswerCard
        about={t("assistant.radio-volume")}
        answer={
          percent === null
            ? "…"
            : percent === 0
              ? t("assistant.radio-muted")
              : `${digits(percent, numerals)}%`
        }
        copy=""
        note={
          !state
            ? undefined
            : state.nowPlaying
              ? state.nowPlaying.name
              : t("assistant.radio-nothing")
        }
      />
      <OpenRadio />
    </>
  );
}

function OpenRadio() {
  const { t } = useWords();
  return (
    <Foot>
      <Action
        label={t("assistant.open-page").replace("{screen}", t("tab.radio"))}
        shortcut="enter"
        tone="main"
        onPress={() => openPage("/radio")}
      />
    </Foot>
  );
}

function Watch({ action, onSettled }: { action: AssistantWatch; onSettled: () => void }) {
  const { t, numerals } = useWords();
  const watch = stopwatch.useStopwatch();
  const running = stopwatch.isRunning(watch);
  const time = clockText(stopwatch.useElapsed(watch, 5), numerals);
  useSaid(spoken.watch(action), DONE);
  useEffect(onSettled, [onSettled]);
  const lap = action === "lap" && watch.laps.length > 0;
  return (
    <>
      <AnswerCard
        about={t("tools.stopwatch")}
        answer={time}
        copy=""
        note={
          action === "lap" && !running
            ? t("assistant.watch-not-running")
            : [
                t(running ? "assistant.watch-running" : "assistant.watch-paused"),
                lap && inDigits(lapsText(t("stopwatch.lap-n"), watch.laps.length), numerals),
              ]
                .filter(Boolean)
                .join(" · ")
        }
      />
      <Foot>
        <Action
          label={t(running ? "radio.pause" : "assistant.watch-start")}
          icon={running ? "pause" : "play"}
          onPress={stopwatch.toggle}
        />
        <Action
          label={t("assistant.open-page").replace("{screen}", t("tools.stopwatch"))}
          shortcut="enter"
          tone="main"
          onPress={() => openPage("/tools?tab=stopwatch")}
        />
      </Foot>
    </>
  );
}

const lapsText = (text: string, laps: number) => text.replace("{n}", String(laps));

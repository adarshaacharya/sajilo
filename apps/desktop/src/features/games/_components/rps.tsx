import { useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "../../../shared/components/icon";
import type { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { useMotionEnabled } from "../../../shared/lib/motion";
import type { RpsHand } from "../../../types/api/RpsHand";
import type { RpsLevel } from "../../../types/api/RpsLevel";
import type { RpsResult } from "../../../types/api/RpsResult";
import type { RpsRound } from "../../../types/api/RpsRound";
import { useOverOnOpen } from "../_lib/use-over-on-open";
import { useRps } from "../games-data";
import { GameIntro } from "./game-intro";
import { GameOver } from "./game-over";
import { RpsHandDrawing, type RpsSide } from "./rps-hand";

type TFn = ReturnType<typeof useSettings>["t"];

const HANDS = ["rock", "paper", "scissors"] as const satisfies readonly RpsHand[];
const LEVELS = ["easy", "medium", "hard"] as const satisfies readonly RpsLevel[];
/** By the key's place, not its character: a Nepali layout types १ there. */
const KEYS: Record<string, RpsHand> = {
  Digit1: "rock",
  Digit2: "paper",
  Digit3: "scissors",
  Numpad1: "rock",
  Numpad2: "paper",
  Numpad3: "scissors",
};

/** The throw, in ms: three pumps, up and down, one word to each; then the
 * hands open, and only after that does the table say who won. */
const PUMP_MS = 135;
/** The last pump of a round that could end the match hangs a little. */
const MATCH_POINT_MS = 300;
const OPEN_MS = 150;
/** How long the winning throw is left to be seen before the result card. */
const FINISH_MS = 900;
/** How many past hands the table shows. */
const PAST = 4;

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));

/** What the arms are doing. */
type Phase = "ready" | "up" | "down" | "open" | "shown";

/**
 * Rock Paper Scissors against the computer, first to three: two arms over a
 * table that pump three times and open together. The computer's hand is
 * locked, in the shell, before yours is picked.
 */
export function Rps({ t }: { t: TFn }) {
  const { data, mutate } = useRps();
  const moving = useMotionEnabled();
  const [phase, setPhase] = useState<Phase>("ready");
  const [beat, setBeat] = useState(0);
  // The round being thrown or just shown; the saved ones are in the view.
  const [picked, setPicked] = useState<RpsHand | null>(null);
  const [round, setRound] = useState<RpsRound | null>(null);
  const [level, setLevel] = useState<RpsLevel | null>(null);
  // Whether the last round has been looked at, and the result card folded.
  const [finished, setFinished] = useState(false);
  const [closed, setClosed] = useState(false);
  const busy = useRef(false);
  // Whether the screen is still open. Set on every mount: React may mount,
  // unmount and mount again.
  const alive = useRef(true);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
    };
  }, []);
  const { overOnOpen, forget } = useOverOnOpen(data ? data.game?.outcome != null : undefined);

  const game = data?.game ?? null;
  const toWin = data?.toWin ?? 0;
  const playing = game !== null && !overOnOpen && game.outcome === null;
  const matchPoint = game !== null && Math.max(game.you, game.computer) === toWin - 1;

  const start = async (next: RpsLevel) => {
    const view = await api.rpsNew(next);
    forget();
    setLevel(next);
    setPhase("ready");
    setPicked(null);
    setRound(null);
    setFinished(false);
    setClosed(false);
    await mutate(view, { revalidate: false });
  };

  const play = useCallback(
    async (hand: RpsHand) => {
      if (busy.current || !playing) return;
      busy.current = true;
      setPicked(hand);
      setRound(null);
      try {
        // Saved before the hands move, so closing the popover loses nothing.
        const thrown = api.rpsThrow(hand);
        if (moving) {
          for (let pump = 0; pump < HANDS.length && alive.current; pump++) {
            setBeat(pump);
            setPhase("up");
            const hangs = matchPoint && pump === HANDS.length - 1;
            await wait(hangs ? MATCH_POINT_MS : PUMP_MS);
            setPhase("down");
            await wait(PUMP_MS);
          }
        }
        const view = await thrown;
        setRound(view.game?.rounds.at(-1) ?? null);
        setPhase("open");
        if (moving) await wait(OPEN_MS);
        // The score only now: before, it would give the throw away.
        await mutate(view, { revalidate: false });
        setPhase("shown");
        if (view.game?.outcome && alive.current) {
          await wait(FINISH_MS);
          setFinished(true);
        }
      } catch {
        setPhase("ready");
        await mutate();
      } finally {
        setPicked(null);
        busy.current = false;
      }
    },
    [playing, matchPoint, moving, mutate],
  );

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const hand = KEYS[event.code];
      if (!hand || event.repeat || event.metaKey || event.ctrlKey || event.altKey) return;
      void play(hand);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [play]);

  if (!data) return null;
  const chosen = level ?? game?.level ?? "medium";
  if (!game || overOnOpen) {
    return <Start level={chosen} onLevel={setLevel} onStart={start} t={t} />;
  }

  const opened = round !== null && (phase === "open" || phase === "shown");
  const result = phase === "shown" ? (round?.result ?? null) : null;
  const pumping = phase === "up" || phase === "down";
  const said = pumping
    ? { title: t(`rps.${HANDS[beat] ?? "rock"}`), why: "" }
    : result && round
      ? {
          title: t(`rps.${result}`),
          why:
            result === "draw"
              ? t("rps.draw-again")
              : t(`rps.beats.${result === "won" ? round.you : round.computer}`),
        }
      : phase === "open"
        ? { title: "", why: "" }
        : { title: t("rps.pick"), why: t("rps.first-to").replace("{n}", String(data.toWin)) };
  const spoken =
    result && round
      ? t("rps.spoken")
          .replace("{you}", t(`rps.${round.you}`))
          .replace("{computer}", t(`rps.${round.computer}`))
          .replace("{result}", t(`rps.${result}`))
      : "";
  const past = game.rounds.slice(-PAST);
  const levelName = t(`sudoku.${game.level}`);

  return (
    <div className="space-y-2">
      <div className="rps-table">
        {(["computer", "you"] as const).map((side) => (
          <div
            key={side}
            className={`rps-arm rps-arm--${side} ${pose(phase, side, result, round)}`}
          >
            <RpsHandDrawing
              hand={opened && round ? round[side] : "rock"}
              side={side}
              seconds={moving ? OPEN_MS / 1000 : 0}
            />
          </div>
        ))}
        {(["computer", "you"] as const).map((side) => (
          <div key={side} className={`rps-side rps-side--${side}`}>
            <div className="rps-score">
              <span>{t(`rps.${side}`)}</span>
              <Pips won={game[side]} of={data.toWin} />
            </div>
            <div className="rps-past">
              {past.map((each, i) => (
                <RpsHandDrawing
                  // biome-ignore lint/suspicious/noArrayIndexKey: a round is its place
                  key={game.rounds.length - past.length + i}
                  hand={each[side]}
                  side={side}
                  className={each.result === (side === "you" ? "lost" : "won") ? "is-beaten" : ""}
                />
              ))}
            </div>
          </div>
        ))}
      </div>

      <div className="rps-say" aria-hidden="true">
        <p className={`rps-say__title ${result ? `rps-say__title--${result}` : ""}`}>
          {said.title}
        </p>
        <p className="rps-say__why">{said.why}</p>
      </div>
      <p className="sr-only" aria-live="polite">
        {spoken}
      </p>

      {game.outcome && finished ? (
        <section className="surface-card space-y-1.5 p-2">
          <LevelChips level={chosen} onLevel={setLevel} t={t} />
          <button
            type="button"
            onClick={() => void start(chosen)}
            className="settings-btn settings-btn--accent w-full justify-center"
          >
            <Icon name="refresh" className="size-3" />
            {t("rps.again")}
          </button>
        </section>
      ) : (
        <div className="rps-cards">
          {HANDS.map((hand, i) => (
            <button
              key={hand}
              type="button"
              onClick={() => void play(hand)}
              aria-label={t(`rps.${hand}`)}
              aria-keyshortcuts={String(i + 1)}
              aria-disabled={picked !== null}
              className={`rps-card ${picked === hand ? "rps-card--picked" : ""}`}
            >
              <span className="rps-card__key">{i + 1}</span>
              <RpsHandDrawing hand={hand} side="you" />
              <span>{t(`rps.${hand}`)}</span>
            </button>
          ))}
        </div>
      )}

      {game.outcome && finished && !closed && (
        <GameOver
          result={game.outcome}
          title={t(game.outcome === "won" ? "rps.match-won" : "rps.match-lost")}
          detail={
            data.habit
              ? t(`rps.habit.${data.habit.after}`).replace(
                  "{hand}",
                  t(`rps.${data.habit.hand}`).toLowerCase(),
                )
              : `${levelName} · ${game.you}–${game.computer}`
          }
          stats={[
            {
              value: String(data.stats.won[LEVELS.indexOf(game.level)] ?? 0),
              label: t("rps.stat.won"),
            },
            {
              value: String(data.stats.lost[LEVELS.indexOf(game.level)] ?? 0),
              label: t("rps.stat.lost"),
            },
            { value: String(data.stats.bestRun), label: t("rps.stat.run") },
          ]}
          againLabel={t("rps.again")}
          onAgain={() => void start(chosen)}
          closeLabel={t("rps.see-table")}
          onClose={() => setClosed(true)}
        />
      )}
    </div>
  );
}

/** How an arm is held: pulled back on a pump, and once the hands are seen,
 * the winner's forward and the loser's knocked back. The same hand twice
 * meets in the middle: a fist bump, a high five, or scissors crossed. */
function pose(phase: Phase, side: RpsSide, result: RpsResult | null, round: RpsRound | null) {
  if (phase === "up") return "rps-arm--up";
  if (!result || !round) return "";
  if (result === "draw") return `rps-arm--meet rps-arm--meet-${round.you}`;
  return (result === "won") === (side === "you") ? "rps-arm--wins" : "rps-arm--beaten";
}

/** Rounds won, as dots filled up to the number that wins the match. */
function Pips({ won, of }: { won: number; of: number }) {
  return (
    <span className="rps-pips" role="img" aria-label={`${won}/${of}`}>
      {Array.from({ length: of }, (_, i) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: a dot is its place
        <i key={i} className={i < won ? "is-won" : ""} />
      ))}
    </span>
  );
}

function LevelChips({
  level,
  onLevel,
  t,
}: {
  level: RpsLevel;
  onLevel: (level: RpsLevel) => void;
  t: TFn;
}) {
  return (
    <div className="space-y-1.5">
      <div className="grid grid-cols-3 gap-1.5">
        {LEVELS.map((each) => (
          <button
            key={each}
            type="button"
            aria-pressed={level === each}
            onClick={() => onLevel(each)}
            className={`toggle-chip ${level === each ? "toggle-chip--on" : "toggle-chip--off"}`}
          >
            {t(`sudoku.${each}`)}
          </button>
        ))}
      </div>
      {/* The levels differ in kind, not only in strength. */}
      <p className="text-center text-[10.5px] text-text-muted">{t(`rps.${level}-note`)}</p>
    </div>
  );
}

function Start({
  level,
  onLevel,
  onStart,
  t,
}: {
  level: RpsLevel;
  onLevel: (level: RpsLevel) => void;
  onStart: (level: RpsLevel) => Promise<void>;
  t: TFn;
}) {
  return (
    <section className="surface-card space-y-3 p-3">
      <GameIntro title={t("rps.title")} rules={t("rps.rules")} t={t} />
      <div className="space-y-1">
        <p className="text-[10.5px] text-text-muted">{t("bagh.level")}</p>
        <LevelChips level={level} onLevel={onLevel} t={t} />
      </div>
      <button
        type="button"
        onClick={() => void onStart(level)}
        className="settings-btn settings-btn--accent w-full justify-center"
      >
        {t("rps.start")}
      </button>
    </section>
  );
}

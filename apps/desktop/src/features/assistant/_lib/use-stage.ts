import { useEffect, useState } from "react";
import { useMotionEnabled } from "../../../shared/lib/motion";
import { MOMENTS } from "../_components/listening";

const TICK_MS = 90;
/** In ticks: before the first word, for a word, for finding the answer, and
 * for reading it. */
const WAIT = 7;
const WORD = 4;
const THINK = 8;
const READ = 34;
/** Into reading a card: Save is pressed, and it is saved. */
const PRESS = 17;
const SAVED = 20;
/** Goes round this often by itself, then rests on the last answer. */
const ROUNDS = 2;

export interface Scene {
  /** Which request is being shown. */
  at: number;
  /** How many of its words were said. */
  said: number;
  step: "listening" | "thinking" | "answered";
  /** A card's Save is being pressed, and what comes of that. */
  pressed: boolean;
  saved: boolean;
  loudness: readonly number[];
  /** Shows that request now, and stays with it. */
  show: (at: number) => void;
}

/** The window somebody looks at: nothing plays in one that is hidden or
 * behind another. */
function useLookedAt(): boolean {
  const [looked, setLooked] = useState(() => document.hasFocus());
  useEffect(() => {
    const see = () => setLooked(true);
    const leave = () => setLooked(false);
    window.addEventListener("focus", see);
    window.addEventListener("blur", leave);
    return () => {
      window.removeEventListener("focus", see);
      window.removeEventListener("blur", leave);
    };
  }, []);
  return looked;
}

/** Plays spoken requests one after the other, each with its answer. With
 * motion turned off there is only the answer. */
export function useStage(requests: readonly string[]): Scene {
  const moves = useMotionEnabled();
  const looked = useLookedAt();
  const [now, setNow] = useState({ turn: 0, tick: 0, chosen: false });
  const [loudness, setLoudness] = useState<readonly number[]>(() => Array(MOMENTS).fill(0));

  const count = Math.max(1, requests.length);
  const at = now.turn % count;
  const words = requests[at]?.split(" ").length ?? 0;
  const spoken = WAIT + words * WORD;
  const answer = spoken + THINK;
  const over = answer + READ;
  const rests = now.tick >= over && (now.chosen || now.turn + 1 >= ROUNDS * count);
  const plays = moves && looked && !rests && words > 0;

  useEffect(() => {
    if (!plays) return;
    const timer = window.setInterval(() => {
      setNow((last) =>
        last.tick < over || last.chosen
          ? { ...last, tick: last.tick + 1 }
          : { ...last, turn: last.turn + 1, tick: 0 },
      );
      setLoudness((last) => [...last.slice(1), 0.25 + Math.random() * 0.7]);
    }, TICK_MS);
    return () => window.clearInterval(timer);
  }, [plays, over]);

  const tick = moves ? now.tick : answer;
  const said = tick < WAIT ? 0 : Math.min(words, Math.floor((tick - WAIT) / WORD) + 1);
  return {
    at,
    said,
    step: tick < spoken ? "listening" : tick < answer ? "thinking" : "answered",
    pressed: tick >= answer + PRESS,
    saved: tick >= answer + SAVED,
    loudness: said > 0 ? loudness : [],
    show: (turn) => setNow({ turn, tick: 0, chosen: true }),
  };
}

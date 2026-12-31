import { useEffect, useState } from "react";
import { useMotionEnabled } from "../../../shared/lib/motion";
import type { Example } from "./use-examples";

const FIRST_MS = 350;
const LETTER_MS = 75;
const ANSWER_MS = 450;
const READ_MS = 2100;

/** Once for each start of the app: moving words beside the calendar every
 * time Today opens would be a nuisance. */
let over = false;

const graphemes = new Intl.Segmenter("ne", { granularity: "grapheme" });
/** As they are seen, so that a Devanagari vowel sign never stands alone. */
const letters = (text: string) => Array.from(graphemes.segment(text), ({ segment }) => segment);

/** True from the first time somebody looks: the popover is loaded long before
 * it is opened. */
function useLookedAt(): boolean {
  const [seen, setSeen] = useState(() => document.hasFocus());
  useEffect(() => {
    if (seen) return;
    const see = () => setSeen(true);
    window.addEventListener("focus", see, { once: true });
    return () => window.removeEventListener("focus", see);
  }, [seen]);
  return seen;
}

/** Types the examples one after the other, each with its answer, and then
 * rests: null. One whose answer isn't known is left out. */
export function useShow(examples: Example[]): Pick<Example, "asks" | "gets"> | null {
  const moves = useMotionEnabled();
  const seen = useLookedAt();
  const [now, setNow] = useState({ at: over ? examples.length : 0, typed: 0, answered: false });
  const example = moves ? examples[now.at] : undefined;
  const typing = example ? letters(example.asks) : [];
  const length = typing.length;
  const known = Boolean(example?.gets);

  useEffect(() => {
    if (!seen) return;
    if (length === 0) {
      over = true;
      return;
    }
    const next = { at: now.at + 1, typed: 0, answered: false };
    const [wait, then] =
      now.typed < length
        ? [now.typed === 0 ? FIRST_MS : LETTER_MS, { ...now, typed: now.typed + 1 }]
        : now.answered
          ? [READ_MS, next]
          : [ANSWER_MS, known ? { ...now, answered: true } : next];
    // Nothing is typed that would have no answer.
    const skips = now.typed === 0 && !known;
    const timer = window.setTimeout(() => setNow(skips ? next : then), wait);
    return () => window.clearTimeout(timer);
  }, [now, length, known, seen]);

  if (!example) return null;
  return {
    asks: typing.slice(0, now.typed).join(""),
    gets: now.answered ? example.gets : null,
  };
}

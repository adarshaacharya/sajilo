import { useCallback, useEffect, useRef, useState } from "react";

/** One sentence by each voice, to be heard before either is downloaded. */
const SAMPLES = import.meta.glob<string>("../sounds/*.wav", {
  query: "?url",
  import: "default",
  eager: true,
});

export type Speaker = "man" | "woman";

const addressOf = (speaker: Speaker) => SAMPLES[`../sounds/${speaker}.wav`];

export const HAS_SAMPLES = Boolean(addressOf("man") && addressOf("woman"));

/** Plays a voice's sentence, in place of one still being said, and tells whose
 * is heard. */
export function useSample(): { heard: Speaker | null; play: (speaker: Speaker) => void } {
  const [heard, setHeard] = useState<Speaker | null>(null);
  const playing = useRef<HTMLAudioElement | null>(null);
  const turn = useRef(0);
  const stop = useCallback(() => {
    turn.current += 1;
    playing.current?.pause();
    playing.current = null;
    setHeard(null);
  }, []);
  useEffect(() => stop, [stop]);
  const play = useCallback(
    async (speaker: Speaker) => {
      stop();
      const mine = turn.current;
      const address = addressOf(speaker);
      if (!address) return;
      try {
        // As the answers are played: the app's own files may not be, only
        // what it holds itself.
        const sound = URL.createObjectURL(await (await fetch(address)).blob());
        const done = () => {
          URL.revokeObjectURL(sound);
          if (mine === turn.current) setHeard(null);
        };
        if (mine !== turn.current) return done();
        const audio = new Audio(sound);
        audio.onended = done;
        audio.onpause = done;
        audio.onerror = done;
        playing.current = audio;
        await audio.play();
        if (mine === turn.current) setHeard(speaker);
      } catch {
        // Silent: the choice is made either way.
      }
    },
    [stop],
  );
  return { heard, play };
}

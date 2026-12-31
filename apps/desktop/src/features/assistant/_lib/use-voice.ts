import { createContext, useCallback, useContext, useEffect, useRef, useState } from "react";
import { api } from "../../../shared/lib/ipc";
import { type Found, written } from "./found";

/** Says a sentence, or null where nothing is said aloud. */
export const Say = createContext<((sentence: string) => void) | null>(null);

/** Hears what an answer found, written down, or null where nobody waits for
 * it. */
export const Tell = createContext<((found: string) => void) | null>(null);

/** Where the answers of one step leave what they found, by their place in it. */
export interface Tells {
  found: (at: number, result: string) => void;
  /** Goes on without the ones still missing. */
  enough: () => void;
}

export const TellEach = createContext<Tells | null>(null);

/** Says `sentence` once, as soon as there is one: an answer often shows a
 * moment before all of it is known. By then it also knows what it `found`,
 * for whatever was to be done with that; a card has nothing to tell until the
 * user has answered it. */
export function useSaid(sentence: string | null, found?: Found) {
  const say = useContext(Say);
  const said = useRef(false);
  const tell = useContext(Tell);
  const told = useRef(false);
  const result = sentence && found ? written(found) : null;
  useEffect(() => {
    if (!tell || !result || told.current) return;
    told.current = true;
    tell(result);
  }, [tell, result]);
  useEffect(() => {
    if (!say || !sentence || said.current) return;
    said.current = true;
    say(sentence);
  }, [say, sentence]);
}

/**
 * The voice that reads an answer out: one sentence after the other, until
 * `hush`. A voice that fails is silent, since the answer is on the screen
 * whatever happens here.
 */
export function useVoice() {
  const [speaking, setSpeaking] = useState(false);
  // What is still to be said belongs to a turn; a new one drops it.
  const turn = useRef(0);
  const last = useRef<Promise<void>>(Promise.resolve());
  const playing = useRef<HTMLAudioElement | null>(null);

  const hush = useCallback(() => {
    turn.current += 1;
    last.current = Promise.resolve();
    playing.current?.pause();
    playing.current = null;
    setSpeaking(false);
  }, []);

  const say = useCallback((sentence: string) => {
    const mine = turn.current;
    // Made now, played when the one before it has ended.
    const sound = api.assistantSay(sentence);
    sound.catch(() => {});
    const next = last.current.then(async () => {
      let address: string | undefined;
      try {
        const file = await sound;
        if (mine !== turn.current) return;
        address = URL.createObjectURL(new Blob([file], { type: "audio/wav" }));
        const audio = new Audio(address);
        playing.current = audio;
        setSpeaking(true);
        await new Promise<void>((resolve, reject) => {
          audio.onended = () => resolve();
          audio.onpause = () => resolve();
          audio.onerror = () => reject(audio.error);
          audio.play().catch(reject);
        });
      } catch {
        // Silent; see above.
      } finally {
        if (address) URL.revokeObjectURL(address);
      }
    });
    last.current = next;
    void next.then(() => {
      if (mine === turn.current && last.current === next) setSpeaking(false);
    });
  }, []);

  useEffect(() => hush, [hush]);
  return { speaking, say, hush };
}

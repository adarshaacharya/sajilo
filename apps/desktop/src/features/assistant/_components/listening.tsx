import { Fragment } from "react";
import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { GOLD, ROUND, WORDS } from "./styles";

/** How many of the latest moments are drawn. */
export const MOMENTS = 18;

/** What the microphone gives, as the bar shows it. */
export interface Hearing {
  /** The computer is asking whether Sajilo may listen. */
  asks: boolean;
  /** The latest moments, 0 to 1, oldest first; none until it hears. */
  loudness: readonly number[];
  /** The words so far. */
  words: string;
  /** How much of the pause that ends the request has gone by, 0 to 1. */
  pause: number;
  /** Open for a while, and nobody spoke. */
  deaf: boolean;
}

export const NOT_YET: Hearing = { asks: false, loudness: [], words: "", pause: 0, deaf: false };

const RING = 2 * Math.PI * 18;

/**
 * The microphone at work, in the bar itself: the words as they are made
 * out, a line that moves with the voice, and a ring that fills while nothing
 * is said. When it is full the request goes by itself; the button sends it
 * sooner.
 *
 * Until the microphone hears, this must not look as if it did: what is said
 * then is lost.
 */
export function Listening({
  hearing,
  first,
  onSend,
}: {
  hearing: Hearing;
  /** Nothing was asked here yet, so it says what could be. */
  first: boolean;
  onSend: () => void;
}) {
  const { t } = useSettings();
  const { asks, loudness, words, pause, deaf } = hearing;
  const opened = loudness.length > 0;
  return (
    <>
      {/* All of it, on more lines as it gets longer; past those the end shows,
          which is what was just said. */}
      <p className={`text-[16px] ${WORDS}`} aria-live="polite">
        <span className="shrink-0">
          {words ? (
            words.split(" ").map((word, index) => (
              // biome-ignore lint/suspicious/noArrayIndexKey: a word is its place in the sentence
              <Fragment key={`${index}-${word}`}>
                <span className="inline-block max-w-full animate-[assistant-word_220ms_ease-out]">
                  {word}
                </span>{" "}
              </Fragment>
            ))
          ) : (
            <span className="text-text-muted">
              {asks
                ? t("assistant.asks-once")
                : !opened
                  ? t("assistant.opening-microphone")
                  : first
                    ? t("assistant.say-this").replace("{example}", t("assistant.example-spoken"))
                    : t("assistant.listening")}
            </span>
          )}
        </span>
      </p>
      <Wave loudness={loudness} deaf={deaf} />
      <button
        type="button"
        disabled={!opened}
        className={`-my-1 ${ROUND} ${GOLD}`}
        onClick={onSend}
        aria-label={t("assistant.send")}
        title={`${t("assistant.send")} (↵)`}
      >
        <Icon name="send" className="size-4" />
        <svg
          viewBox="0 0 40 40"
          className="absolute -inset-1 size-[42px] -rotate-90"
          aria-hidden="true"
        >
          <circle
            className="fill-none stroke-accent-mark stroke-2 transition-[stroke-dashoffset] duration-80 ease-linear"
            cx="20"
            cy="20"
            r="18"
            strokeDasharray={RING}
            strokeDashoffset={RING * (1 - pause)}
          />
        </svg>
      </button>
    </>
  );
}

/** A line that moves with the voice, from its latest moments. */
export function Wave({ loudness, deaf = false }: { loudness: readonly number[]; deaf?: boolean }) {
  const moments = [...Array<number>(MOMENTS).fill(0), ...loudness].slice(-MOMENTS);
  return (
    <div
      className="-my-0.5 flex h-[30px] shrink-0 items-center gap-[2.5px] in-data-example:gap-0.5"
      aria-hidden="true"
    >
      {moments.map((level, index) => (
        <span
          // biome-ignore lint/suspicious/noArrayIndexKey: a place on the line, not a thing
          key={index}
          className={`h-full w-[3px] rounded-[2px] transition-transform duration-80 ease-linear ${deaf ? "bg-text-muted opacity-50" : "bg-accent-fill"}`}
          style={{ transform: `scaleY(${Math.max(0.1, level)})` }}
        />
      ))}
    </div>
  );
}

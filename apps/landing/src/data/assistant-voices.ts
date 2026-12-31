import type { Voice } from "../../../showcase/src/ask/page";

/** The recordings on /assistant, in `public/assets/voices/`. Each is one
 * person's own voice, given for this page; the loudness is measured from the
 * file, and when each word begins is read off the pauses in it. */
export const VOICES: Record<string, Voice & { text: string }> = {
  date: {
    text: "आज कति गते हो",
    loudness: [0.01, 0.01, 0.65, 0.94, 0.96, 0.6, 0.83, 0.8, 0.62, 0.83, 0.16, 0.68, 0.66, 1.0, 0.13, 0.54, 0.51, 0.61, 0.72, 0.21],
    words: [110, 310, 610, 890],
  },
  qatar: {
    text: "कतारमा अहिले कति बज्यो",
    loudness: [0.01, 0.01, 0.1, 0.97, 0.34, 0.79, 0.97, 1.0, 0.57, 0.49, 0.8, 0.8, 0.73, 0.59, 0.57, 0.32, 0.59, 0.53, 0.23, 0.51, 0.53, 0.59, 0.27, 0.27, 0.52, 0.19],
    words: [100, 520, 880, 1120],
  },
};

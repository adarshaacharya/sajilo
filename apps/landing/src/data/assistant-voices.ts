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
  both: {
    text: "आज कति गते हो अनि काठमाडौंको मौसम कस्तो छ",
    loudness: [0.02, 0.03, 0.37, 0.85, 0.87, 0.77, 0.42, 0.92, 0.25, 0.79, 0.85, 0.2, 0.78, 0.33, 1.0, 0.79, 0.71, 0.86, 0.81, 1.0, 0.68, 0.65, 0.5, 0.3, 0.29, 0.87, 0.57, 0.19, 0.47, 0.71, 0.44, 0.57, 0.31, 0.63, 0.55, 0.51, 0.7, 0.62, 0.27, 0.52, 0.43, 0.31, 0.65, 0.51, 0.16, 0.4, 0.53, 0.27, 0.64, 0.46, 0.08],
    words: [160, 430, 720, 980, 1120, 1460, 2080, 2520, 2880],
  },
};

/**
 * One question, however it is spelled: Nepali in English letters has no fixed
 * spelling, and "cha", "chha" and "xa" are one word. Two questions that come
 * to the same here were asked for the same thing. Only for finding a recorded
 * question again: the app gives the words to the model as they are.
 */
const FOLDS: [RegExp, string][] = [
  [/[?!.,“”"'।]/g, " "],
  [/\bx/g, "ch"],
  [/chh/g, "ch"],
  [/aa+/g, "a"],
  [/ee+/g, "i"],
  [/oo+/g, "u"],
  [/w/g, "v"],
  [/z/g, "j"],
  [/ph/g, "f"],
  [/([bcdfghjklmnpqrstvxyz])\1/g, "$1"],
  [/ँ/g, "ं"],
  [/ी/g, "ि"],
  [/ू/g, "ु"],
  [/\s+/g, " "],
];

export const sounds = (text: string): string =>
  FOLDS.reduce((now, [from, to]) => now.replace(from, to), text.toLowerCase().normalize("NFC")).trim();

/**
 * The second look at a question, after the one on the person's computer.
 *
 * The rules are those of `crates/sajilo-core/src/sharing.rs`, over the same
 * lists. It is looked at again because an old Sajilo has old lists, and because
 * anyone can send anything here. Other spellings of a name are only found on
 * the computer: that needs the engine behind Nepali typing.
 */

import actionList from "../../../data/sharing/actions.txt";
import ownList from "../../../data/sharing/own.txt";
import peopleList from "../../../data/sharing/people.txt";
import privateList from "../../../data/sharing/private.txt";
import selfList from "../../../data/sharing/self.txt";

/** Where the app left out a word it didn't know. */
const GAP = "[?]";
const LONGEST = 160;
const LONG_NUMBER = 5;
const SAID_NUMBER = 4;

const FIGURES = new Set(
  (
    "sunya ek dui tin teen char panch paanch chha chhau sat saat aath nau " +
    "zero one two three four five six seven eight nine " +
    "शून्य सुन्य एक दुई दुइ तीन तिन चार पाँच पांच छ सात आठ नौ"
  ).split(" "),
);

// Longer ones first, so हरूलाई isn't taken for लाई.
const ENDINGS = "हरूलाई हरुलाई हरूको हरुको हरूले हरू हरु सँग देखि कहाँ सम्म लाई बाट को का की ले मा नै".split(" ");
const ENDINGS_TYPED = "harulai haruko harule haru sanga samma bata lai ko ka le ma".split(" ");

/** Nepali and English letters, figures and ordinary signs, on one line. */
const PLAIN = /^[\x20-\x7e\u0900-\u097f\u200c\u200d‘’“”–—…₹]+$/;
const ADDRESS = /@|:\/\/|www\.|(?:^|\s)[^\s/]*[a-z][^\s/]*\.[a-z]{2,}(?:[\s/]|$)/;
/** Vowel signs and the virama are part of a word though not letters. */
const WORD = /[\p{L}\p{N}\u0900-\u0963\u200d]+/gu;

function listed(text: string): Set<string> {
  return new Set(
    text
      .split("\n")
      .filter((line) => !line.startsWith("#"))
      .flatMap((line) => line.split(/\s+/))
      .filter((word) => word !== ""),
  );
}

const ACTIONS = listed(actionList);
const PRIVATE = new Set([...listed(privateList), ...listed(peopleList), ...listed(ownList)]);
const SELF = listed(selfList);

/** A word as it is, and without an ending. */
function forms(word: string): string[] {
  const typed = /^[\x00-\x7f]*$/.test(word);
  const ending = (typed ? ENDINGS_TYPED : ENDINGS).find((known) => word.endsWith(known));
  const stem = ending === undefined ? "" : word.slice(0, -ending.length);
  return stem.length > (typed ? 2 : 0) ? [word, stem] : [word];
}

function hasLongNumber(text: string): boolean {
  return text.split(/[^\d \-.,/]/).some((part) => part.replace(/\D/g, "").length >= LONG_NUMBER);
}

function hasSaidNumber(words: string[]): boolean {
  let said = 0;
  return words.some((word) => {
    said = /^\d$/.test(word) || FIGURES.has(word) ? said + 1 : 0;
    return said >= SAID_NUMBER;
  });
}

/** Whether `action` is one whose questions may be here at all. */
export function isOpen(action: string): boolean {
  return ACTIONS.has(action);
}

/** Whether `question`, which came to `actions`, has to be thrown away. */
export function isPrivate(question: string, actions: string[]): boolean {
  if (!actions.every(isOpen)) return true;
  if (question.trim() === "" || [...question].length > LONGEST || !PLAIN.test(question)) return true;
  const text = question
    .replace(/[०-९]/g, (figure) => String(figure.charCodeAt(0) - 0x966))
    .toLowerCase();
  if (ADDRESS.test(text) || hasLongNumber(text)) return true;
  const words = text.match(WORD) ?? [];
  if (words.length === 0 || hasSaidNumber(words)) return true;
  if (words.some((word) => forms(word).some((form) => PRIVATE.has(form)))) return true;
  const gaps = question.split(GAP).length - 1;
  if (actions.length === 0) return gaps > 0 || words.some((word) => forms(word).some((form) => SELF.has(form)));
  return gaps > 1;
}

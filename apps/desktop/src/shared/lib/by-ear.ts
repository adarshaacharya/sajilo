/* Whether a word in English letters and one in Devanagari are the same word
 * said aloud: "police" and `पुलिस`, "tourist" and `टुरिस्ट`, "mantralaya" and
 * `मन्त्रालय`. The voice writes everything in Devanagari, while many names are
 * kept in English.
 *
 * There is no list of words. Each is taken apart into its consonants and the
 * vowels around them. The consonants have to be the same, and the vowels ones
 * that English spelling writes for the Nepali letter. It finds spellings, never
 * meanings: "police" isn't `प्रहरी`. */

/** Before, between and after the consonants: one vowel more than there are
 * consonants, each of `a e i o u`, or empty. A consonant is every sound it can
 * stand for, one letter each, with a capital for a breathed one. */
type Sounds = { consonants: string[]; vowels: string[] };

const DEVANAGARI = /[\u0900-\u097f]/;
/** Two consonants written as one: nothing is said between them. */
const JOINED = "-";

const NEPALI = new Map(
  (
    [
      ["क", "k"],
      ["ख", "K"],
      ["ग", "g"],
      ["घ", "G"],
      ["च", "c"],
      ["छ", "C"],
      ["ज", "j"],
      ["झ", "J"],
      ["टत", "t"],
      ["ठथ", "T"],
      ["डद", "d"],
      ["ढध", "D"],
      ["ङञणनंँ", "n"],
      ["प", "p"],
      ["फ", "P"],
      ["बव", "b"],
      ["भ", "B"],
      ["म", "m"],
      ["र", "r"],
      ["ल", "l"],
      ["शषस", "s"],
      ["ह", "h"],
    ] as const
  ).flatMap(([letters, sound]) => [...letters].map((letter) => [letter, sound])),
);

const NEPALI_VOWELS = new Map(
  (
    [
      ["अआा", "a"],
      ["इईिी", "i"],
      ["उऊुू", "u"],
      ["एे", "e"],
      ["ऐै", "ai"],
      ["ओोऑॉ", "o"],
      ["औौ", "ou"],
    ] as const
  ).flatMap(([letters, sound]) => [...letters].map((letter) => [letter, sound])),
);

function inNepali(word: string): Sounds {
  const consonants: string[] = [];
  const vowels = [""];
  const add = (sound: string) => {
    vowels[vowels.length - 1] = `${vowels.at(-1)}${sound}`.replace(JOINED, "");
  };
  const all = [...word.normalize("NFC")];
  all.forEach((letter, index) => {
    const consonant = NEPALI.get(letter);
    if (consonant) {
      // `क्क` is one, held longer.
      if (vowels.at(-1) === JOINED && consonants.at(-1) === consonant) {
        vowels[vowels.length - 1] = "";
        return;
      }
      consonants.push(consonant);
      vowels.push("ंँ".includes(letter) ? JOINED : "");
    } else if (letter === "्") vowels[vowels.length - 1] = JOINED;
    else if (letter === "य" && index > 0) add("i");
    else if (letter === "य") {
      consonants.push("y");
      vowels.push("");
    } else if (letter === "ऋ" || letter === "ृ") {
      consonants.push("r");
      vowels.push("i");
    } else add(NEPALI_VOWELS.get(letter) ?? "");
  });
  return nasal(consonants, vowels);
}

/** What English and romanised Nepali write for one sound, the longer first. */
const SPELLINGS: [RegExp, string][] = [
  [/igh(?=t)/y, "i"],
  [/[ts]ion/y, "S-n"],
  [/tch/y, "C"],
  [/chh/y, "c"],
  [/sch/y, "sk"],
  [/ch/y, "C"],
  [/kh/y, "K"],
  [/gh/y, "G"],
  [/jh/y, "J"],
  [/th/y, "T"],
  [/dh/y, "D"],
  [/ph|f/y, "P"],
  [/bh/y, "B"],
  [/sh/y, "S"],
  [/ck|q(?!u)|c(?![eiy])/y, "k"],
  [/qu/y, "kb"],
  [/c/y, "S"],
  [/x/y, "kS"],
  [/[vw](?=.)/y, "V"],
  [/w/y, "u"],
  [/ng(?![aeiouylr])/y, "n"],
  [/z/y, "j"],
  // "agency" is said with a j and "disaster" with a z; "girl" and "basic" not.
  [/g(?=[eiy])/y, "Y"],
  [/s(?=[aeiouy]|n)/y, "Z"],
];

const ROMAN: Record<string, string> = { C: "cC", c: "C", S: "s", V: "bB", Y: "gj", Z: "sj" };

function inRoman(word: string): Sounds {
  const consonants: string[] = [];
  const vowels = [""];
  const text = word.toLowerCase();
  let last = "";
  for (let at = 0; at < text.length; ) {
    let sounds = text[at] ?? "";
    let length = 1;
    for (const [spelling, sound] of SPELLINGS) {
      spelling.lastIndex = at;
      const found = spelling.exec(text);
      if (!found) continue;
      // First in a word, or after a consonant, an s is an s.
      sounds = sound === "Z" && !/[aeiouy]/.test(text[at - 1] ?? "") ? "s" : sound;
      length = found[0].length;
      break;
    }
    for (const sound of sounds) {
      const vowel = sound === "y" && at > 0 ? "i" : /[aeiou]/.test(sound) ? sound : "";
      if (vowel) vowels[vowels.length - 1] += vowel;
      else if (/[a-z]/i.test(sound) && sound !== last) {
        consonants.push(ROMAN[sound] ?? sound);
        vowels.push("");
      }
      last = sound;
    }
    at += length;
  }
  return nasal(consonants, vowels);
}

/** Before another consonant, m and n are written for each other. */
function nasal(consonants: string[], vowels: string[]): Sounds {
  const joined = (index: number) =>
    index + 1 < consonants.length && (vowels[index + 1] === JOINED || vowels[index + 1] === "");
  return {
    vowels,
    consonants: consonants.map((each, index) => (each === "m" && joined(index) ? "mn" : each)),
  };
}

/** What each vowel of English spelling is written as in Nepali. */
const WRITTEN: Record<string, string> = { a: "ae", e: "ei", i: "i", o: "oua", u: "u" };

/** And where one English vowel is written as two: "license" and `लाइसेन्स`,
 * "bank" and `बैंक` or `ब्यांक`, "security" and `सेक्युरिटी`. */
const ENGLISH = new Set(["iai", "aai", "aia", "uiu"]);

type Vowel = { sounds: string; before: string | undefined; where: "first" | "inside" | "last" };

function sameVowel(roman: string, { sounds, before, where }: Vowel): boolean {
  if (sounds === JOINED) return roman === "";
  if (sounds === "") {
    // The short a, which Nepali doesn't write, and English says most vowels so.
    // Last in a word it is only said after two consonants (`मित्र`, "mitra"),
    // and the English e isn't.
    if (where === "inside") return !roman.includes("i");
    if (roman === "" || where === "first") return roman === "";
    return roman === "e" || (roman === "a" && before === JOINED);
  }
  if (where === "inside" && ENGLISH.has(roman + sounds)) return true;
  if (where === "last" && roman === "e") return sounds === "e";
  // An i that is written is said, and nothing is said that isn't written.
  return (
    (!roman.includes("i") || /[ie]/.test(sounds)) &&
    [...sounds].every((sound) => [...roman].some((vowel) => WRITTEN[vowel]?.includes(sound)))
  );
}

const known = new Map<string, Sounds>();

function soundsOf(word: string): Sounds {
  let sounds = known.get(word);
  if (!sounds) {
    sounds = DEVANAGARI.test(word) ? inNepali(word) : inRoman(word);
    known.set(word, sounds);
  }
  return sounds;
}

/** One word in each script, said the same. `false` for two in one script. */
export function sameByEar(one: string, other: string): boolean {
  if (DEVANAGARI.test(one) === DEVANAGARI.test(other)) return false;
  const [nepali, roman] = (DEVANAGARI.test(one) ? [one, other] : [other, one]).map(soundsOf) as [
    Sounds,
    Sounds,
  ];
  const last = nepali.consonants.length;
  return (
    last > 1 &&
    last === roman.consonants.length &&
    nepali.consonants.every((each, index) =>
      [...each].some((sound) => roman.consonants[index]?.includes(sound)),
    ) &&
    nepali.vowels.every((sounds, index) =>
      sameVowel(roman.vowels[index] ?? "", {
        sounds,
        before: nepali.vowels[index - 1],
        where: index === 0 ? "first" : index === last ? "last" : "inside",
      }),
    )
  );
}

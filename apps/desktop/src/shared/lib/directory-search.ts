import type { Contact } from "../../types/api/Contact";
import type { DirectoryNeed } from "../../types/api/DirectoryNeed";
import type { DirectoryPack } from "../../types/api/DirectoryPack";
import type { Office } from "../../types/api/Office";
import type { Place } from "../../types/api/Place";
import type { Website } from "../../types/api/Website";
import { sameByEar } from "./by-ear";

/* Finds numbers, services and offices from a word or a whole question, in
 * English, Nepali or romanised Nepali: "passport", "how do I renew my
 * licence", "pokhara ko wada karyalaya". No model and no network: filler words
 * are dropped, what's left is matched to the pack's `needs` (what people come
 * for, and where it is handled) and to names, in either script by how it is
 * said, and a word nothing knows is tried again by its rough sound. The idea of a hand-kept list of needs is GovTech
 * Nepal's, whose own search works this way. */

export type DirectorySources = {
  directory: Pick<DirectoryPack, "contacts" | "websites" | "needs">;
  /** Empty until the office list has been read. */
  offices: Office[];
  places: Place[];
  /** The reader's district, for an office everyone has their own of. */
  district: string;
};

type Found = { contacts: Contact[]; websites: Website[]; offices: Office[] };
export type NeedFound = Found & { need: DirectoryNeed };
export type DirectoryResults = Found & {
  needs: NeedFound[];
  /** Nothing fits the whole search; these fit part of it or sound like it. */
  closest: boolean;
};

const MAX_NEEDS = 3;
/** Municipalities offered when the search names a district, or no place. */
const MAX_LOCAL = 4;

/* ------------------------------------------------------------------- words */

const words = (text: string) => new Set(text.split(/\s+/).filter(Boolean).map(fold));

/** Words of a question that say nothing about what is wanted. */
const FILLER = words(`
  how do does did i im the a an to for of in on at is are was be been what where which who whom when
  why can could should would will my me we us our you your it its this that these those and or with
  from about please need want wanted get got getting find looking look tell give show there here have
  has had any some near nearest nearby closest go going
  kasari ke ko ka ki kaa kii ma maa ra kati kaha kahaa kahan kun kasle kaslai kahile mero hamro lai
  ho cha chha chan huncha hunchha hune parcha parchha paryo parne lagi laagi chahiyo chahincha chaiyo
  cahiyo bata baata le hola ani malai najik najikai najikko tira sanga garda
  कसरी के को का की मा र कति कहाँ कहां कुन कसले कसलाई कहिले मेरो हाम्रो लाई छ छन् हो हुन्छ हुने पर्छ पर्ने
  पर्‍यो लागि चाहियो चाहिन्छ बाट ले होला अनि पनि मलाई नजिक नजिकै नजिकको तिर सँग गर्दा म
`);

/** Words that shape a question but can't answer it alone: "bill" is about
 * electricity or water only once one of them is named too. */
const WEAK = words(`
  office offices number numbers phone contact address website site online app form apply application
  applying new renew renewal renewing make making check checking status track register registration
  pay paying payment bill card certificate complaint complain report fee fees cost price date time
  time today now download open lost government govt nepal nepali department ministry
  help call change changing correct correction name work working issue problem service services
  karyalaya karyalay samparka thegana farum nabikaran nawikaran banaune banaunu banauna banaune garne
  garnu garna line linu lina tirne tirnu tirna bharne bharna herne hernu herna kholne darta gunaso
  ujuri shulka sulka dastur miti aaja ahile naya harayo haraeko sarkari mantralaya bibhag
  jane jana jaane gayo bhayo bhako pathaune sachyaune sahayog kaam
  कार्यालय नम्बर नम्वर फोन सम्पर्क ठेगाना वेबसाइट अनलाइन एप फारम आवेदन नयाँ नवीकरण बनाउने बनाउनु
  बनाउन गर्ने गर्नु गर्न लिने लिनु लिन तिर्ने तिर्नु तिर्न भर्ने भर्न हेर्ने हेर्नु हेर्न खोल्ने दर्ता गुनासो
  उजुरी शुल्क दस्तुर मिति आज अहिले हरायो हराएको प्रमाणपत्र कार्ड बिल भुक्तानी नेपाल सरकारी विभाग
  मन्त्रालय नेपाली जाने जान गयो भयो भएको सच्याउने सहयोग काम
`);

const DIGITS = "०१२३४५६७८९";

/**
 * Spelling folded to what people agree on. A Nepali name has many roman
 * spellings (Bheemdatta, Bhimdatta) and is often typed with the wrong vowel
 * length or व for ब, so those differences don't count.
 */
export function fold(text: string): string {
  return (
    text
      .toLowerCase()
      .replace(/[०-९]/g, (digit) => String(DIGITS.indexOf(digit)))
      .replace(/aa/g, "a")
      .replace(/ee/g, "i")
      .replace(/oo/g, "u")
      .replace(/chh/g, "ch")
      .replace(/sh/g, "s")
      .replace(/ph/g, "f")
      .replace(/[wv]/g, "b")
      .replace(/ी/g, "ि")
      .replace(/ू/g, "ु")
      .replace(/ई/g, "इ")
      .replace(/ऊ/g, "उ")
      .replace(/व/g, "ब")
      .replace(/[शष]/g, "स")
      // Nasals are written several ways: ँ, ं, or ङ् ञ् ण् न् म्.
      .replace(/[ँं]|[ङञणनम]्/g, "")
      .replace(/[\u200b-\u200f]/g, "")
      .replace(/[^\p{L}\p{M}\p{N}]+/gu, " ")
      .trim()
  );
}

const CONSONANTS: Record<string, string> = Object.fromEntries(
  [
    ["कखक़ख़", "k"],
    ["गघ", "g"],
    ["चछ", "c"],
    ["जझ", "j"],
    ["टठतथ", "t"],
    ["डढदध", "d"],
    ["ङञणन", "n"],
    ["पफ", "p"],
    ["बभव", "b"],
    ["म", "m"],
    ["य", "y"],
    ["रऋृ", "r"],
    ["ल", "l"],
    ["शषस", "s"],
    ["ह", "h"],
  ].flatMap(([letters = "", sound = ""]) => [...letters].map((letter) => [letter, sound])),
);

/** A folded word by its consonants, the same for both scripts: `pasport`,
 * `passport` and `पासपोर्ट` are all `psprt`. */
function sound(word: string): string {
  const latin = /[\u0900-\u097f]/.test(word)
    ? [...word].map((letter) => CONSONANTS[letter] ?? "").join("")
    : word
        .replace(/ch/g, "C")
        .replace(/([kgjtdb])h/g, "$1")
        .replace(/f/g, "p")
        .replace(/x/g, "ks")
        .replace(/z/g, "j")
        .replace(/q/g, "k")
        .replace(/c(?=[eiy])/g, "s")
        .replace(/c/g, "k")
        .replace(/C/g, "c")
        .replace(/[aeiou]/g, "");
  return latin.replace(/(.)\1+/g, "$1");
}

type Word = {
  forms: string[];
  /** As it was written, without its ending: `fold` takes away sounds. */
  written: string;
  sound: string;
  weak: boolean;
  /** A name of a few letters (NEA, VAT) rather than the start of a word. */
  short?: boolean;
};

/** Case endings written onto a word: `नागरिकताको`, `pokharama`. */
const ENDINGS = [
  ...["हरूको", "हरुको", "हरू", "हरु", "लाई", "बाट", "सँग", "को", "का", "की", "मा", "ले"].map(
    (ending) => ({ ending, folded: fold(ending), stem: 2 }),
  ),
  ...["ko", "ma", "lai", "bata"].map((ending) => ({ ending, folded: ending, stem: 5 })),
];

/** `text` in its pieces, as they were written. */
const piecesOf = (text: string) =>
  text
    .toLowerCase()
    .replace(/[\u200b-\u200f]/g, "")
    .split(/[^\p{L}\p{M}\p{N}]+/u)
    .filter((piece) => fold(piece) !== "");

function toWord(piece: string): Word {
  const text = fold(piece);
  const forms = [text];
  let written = piece;
  for (const { ending, folded, stem } of ENDINGS) {
    if (text.endsWith(folded) && text.length - folded.length >= stem) {
      forms.push(text.slice(0, -folded.length));
      if (piece.endsWith(ending)) written = piece.slice(0, -ending.length);
      break;
    }
  }
  return {
    forms,
    written,
    sound: sound(forms.at(-1) ?? text),
    weak: forms.some((form) => WEAK.has(form)),
  };
}

function readQuery(query: string): Word[] {
  const all = piecesOf(query).map(toWord);
  const kept = all.filter((word) => !FILLER.has(word.forms[0] ?? ""));
  return kept.length > 0 ? kept : all;
}

const sameWord = (one: string, other: string) => fold(one) === fold(other) || sameByEar(one, other);

/** One name, whichever script each is written in and however it is spelt. */
export function sameName(one: string, other: string): boolean {
  const [a, b] = [piecesOf(one), piecesOf(other)];
  return (
    a.length > 0 &&
    a.length === b.length &&
    a.every((piece, index) => sameWord(piece, b[index] ?? ""))
  );
}

/** Whether `name` has every word of `some`, in either script. */
export function hasWords(name: string, some: string): boolean {
  const [all, wanted] = [piecesOf(name), piecesOf(some)];
  return wanted.length > 0 && wanted.every((word) => all.some((piece) => sameWord(piece, word)));
}

/* ------------------------------------------------------------------- needs */

/** Same word, its start while it is being typed, or one that sounds like it. */
function says(word: Word, meant: Word): boolean {
  const target = meant.forms[0] ?? "";
  for (const form of word.forms) {
    if (form === target || form === `${target}s`) return true;
    if (form.length >= 4 && target.startsWith(form) && form.length / target.length >= 0.6) {
      return true;
    }
    // "blocked" for "block", "Korean" for "Korea".
    if (target.length >= 4 && form.startsWith(target) && form.length - target.length <= 3) {
      return true;
    }
  }
  if (sameByEar(word.written, meant.written)) return true;
  return word.sound.length >= 4 && word.sound === meant.sound;
}

const phrases = new WeakMap<DirectoryNeed, Word[][]>();

function phrasesOf(need: DirectoryNeed): Word[][] {
  let read = phrases.get(need);
  if (!read) {
    read = need.phrases.map((phrase) => piecesOf(phrase).map(toWord));
    phrases.set(need, read);
  }
  return read;
}

type Where = { words: Set<Word>; districts: string[]; locals: Office[] };

const LOCAL_LEVELS = [
  "metropolitanCity",
  "subMetropolitanCity",
  "municipality",
  "ruralMunicipality",
];

/** The district or municipality the search names, if it names one. */
function readPlace(search: Word[], { offices, places }: DirectorySources): Where {
  const where: Where = { words: new Set(), districts: [], locals: [] };
  const named = (word: Word, ...names: string[]) =>
    names.some((name) => word.forms.includes(fold(name).split(" ")[0] ?? ""));
  for (const word of search) {
    if (word.weak) continue;
    const districts = places.filter((place) => named(word, place.district, place.districtNe));
    const locals = offices.filter(
      (office) => LOCAL_LEVELS.includes(office.kind) && named(word, office.name, office.nameNe),
    );
    if (districts.length + locals.length === 0) continue;
    where.words.add(word);
    where.districts.push(...districts.map((place) => place.district));
    where.locals.push(...locals);
  }
  // "Pokhara, Kaski" is the one Pokhara, not every municipality of Kaski too.
  const both = where.locals.filter((office) => where.districts.includes(office.district ?? ""));
  if (both.length > 0 && where.words.size > 1) where.locals = both;
  return where;
}

function localOffices(need: DirectoryNeed, where: Where, sources: DirectorySources): Office[] {
  if (!need.local) return [];
  const inDistricts = (districts: string[], kinds: string[]) =>
    sources.offices.filter(
      (office) => kinds.includes(office.kind) && districts.includes(office.district ?? ""),
    );
  const named = where.districts.length > 0;
  if (need.local === "municipality") {
    if (where.locals.length > 0) return where.locals.slice(0, MAX_LOCAL);
    return inDistricts(named ? where.districts : [sources.district], LOCAL_LEVELS)
      .sort((a, b) => LOCAL_LEVELS.indexOf(a.kind) - LOCAL_LEVELS.indexOf(b.kind))
      .slice(0, MAX_LOCAL);
  }
  const around = where.locals.map((office) => office.district ?? "");
  const districts = named ? where.districts : around.length > 0 ? around : [sources.district];
  return inDistricts(districts, ["districtAdministration"]).slice(0, MAX_LOCAL);
}

type Scored = { found: NeedFound; whole: boolean; score: number };

function searchNeeds(search: Word[], sources: DirectorySources): Scored[] {
  const strong = search.filter((word) => !word.weak);
  const wanted = strong.length > 0 ? strong : search;
  const where = readPlace(search, sources);
  const { contacts, websites, needs } = sources.directory;

  const scored: Scored[] = [];
  for (const need of needs) {
    const covered = new Set<Word>();
    let longest = 0;
    for (const phrase of phrasesOf(need)) {
      const used = phrase.map((meant) => search.find((word) => says(word, meant)));
      if (used.some((word) => word === undefined)) continue;
      for (const word of used) if (word) covered.add(word);
      longest = Math.max(longest, phrase.length);
    }
    if (!wanted.some((word) => covered.has(word))) continue;
    // A place narrows a need to one's own office; it never rules a need out.
    for (const word of where.words) covered.add(word);

    const hits = wanted.filter((word) => covered.has(word)).length;
    if (hits / wanted.length < 0.5) continue;
    const local = localOffices(need, where, sources);
    const listed = (need.offices ?? []).flatMap(
      (id) => sources.offices.find((office) => office.id === id) ?? [],
    );
    scored.push({
      found: {
        need,
        contacts: contacts.filter((contact) => need.numbers?.includes(contact.number)),
        websites: (need.websites ?? []).flatMap(
          (url) => websites.find((website) => website.url === url) ?? [],
        ),
        offices: need.local ? [...local, ...listed] : listed,
      },
      whole: hits === wanted.length,
      // More of the search explained, then the more exact phrase: "police
      // report" is the clearance certificate before it is the police.
      score: covered.size + longest,
    });
  }
  scored.sort((a, b) => Number(b.whole) - Number(a.whole) || b.score - a.score);
  const best = scored[0];
  return scored
    .filter((item) => item.whole === best?.whole && item.score >= best.score - 1)
    .slice(0, MAX_NEEDS);
}

/* ------------------------------------------------------------------- names */

type Entry<T> = {
  item: T;
  names: string[];
  /** The words of the names, as they were written. */
  written: string[];
  text: string[];
  sounds?: string[];
};

/** Lists indexed once each. The packs are replaced, never edited, so a new
 * list is a new index. */
const indexes = new WeakMap<object, unknown>();

function indexed<T>(items: T[], ready: boolean, read: (item: T) => Omit<Entry<T>, "item">) {
  const cached = indexes.get(items) as Entry<T>[] | undefined;
  if (cached) return cached;
  const index = items.map((item) => ({ item, ...read(item) }));
  if (ready) indexes.set(items, index);
  return index;
}

function entry(names: string[], rest: (string | undefined)[]) {
  const folded = names.map(fold);
  return {
    names: folded,
    written: names.flatMap(piecesOf),
    text: [...folded, ...rest.map((text) => fold(text ?? ""))].join(" ").split(" "),
  };
}

function hostWords(url: string | undefined): string {
  return url?.replace(/^https?:\/\/(www\.)?/, "").split("/")[0] ?? "";
}

function indexAll({ directory, offices, places }: DirectorySources) {
  const nepali = new Map<string, string>();
  for (const place of places) {
    nepali.set(place.district, place.districtNe);
    nepali.set(place.province, place.provinceNe);
  }
  return {
    contacts: indexed(directory.contacts, true, (item) =>
      entry(
        [item.name, item.nameNe],
        [item.description, item.descriptionNe, item.number, item.number.replaceAll("-", "")],
      ),
    ),
    websites: indexed(directory.websites, true, (item) =>
      entry([item.name, item.nameNe], [item.description, item.descriptionNe]),
    ),
    // The place names arrive on their own; until then, index without keeping it.
    offices: indexed(offices, places.length > 0, (item) =>
      entry(
        [item.name, item.nameNe],
        [
          item.district,
          nepali.get(item.district ?? ""),
          item.province,
          nepali.get(item.province ?? ""),
          hostWords(item.website),
          item.keywords,
        ],
      ),
    ),
  };
}

/** At the start of a word; inside one only when long enough to mean it. */
function inText(word: Word, text: string[]): boolean {
  return word.forms.some((form) =>
    word.short
      ? text.includes(form)
      : text.some((part) => part.startsWith(form) || (form.length >= 5 && part.includes(form))),
  );
}

/** In the entry as it is typed, or in its name as it is said. */
function has<T>(word: Word, item: Entry<T>): boolean {
  return inText(word, item.text) || item.written.some((piece) => sameByEar(word.written, piece));
}

function sameSound<T>(word: Word, item: Entry<T>): boolean {
  if (word.sound.length < 3) return false;
  item.sounds ??= item.text.map(sound);
  return item.sounds.some(
    (part) => part === word.sound || (word.sound.length >= 4 && part.startsWith(word.sound)),
  );
}

function rankOf<T>(item: Entry<T>, needle: string, search: Word[]): number {
  if (item.names.includes(needle)) return 0;
  if (item.names.some((name) => name.startsWith(needle))) return 1;
  if (item.names.some((name) => name.includes(` ${needle}`))) return 2;
  // The weak words can't pick an entry, but they do order the picked ones.
  const starts = (word: Word) =>
    word.forms.some((form) => item.text.some((part) => part.startsWith(form))) ||
    item.written.some((piece) => sameByEar(word.written, piece));
  return 3 + search.filter((word) => !starts(word)).length;
}

type Test = <T>(item: Entry<T>) => boolean;

function searchNames(search: Word[], sources: DirectorySources, test: Test): Found {
  const index = indexAll(sources);
  const lists: Entry<unknown>[][] = [index.contacts, index.websites, index.offices];
  for (const word of search) {
    const [form = ""] = word.forms;
    word.short =
      form.length <= 3 && lists.some((list) => list.some((item) => item.text.includes(form)));
  }
  const needle = search.map((word) => word.forms[0]).join(" ");
  const pick = <T>(items: Entry<T>[], home: (item: T) => boolean): T[] =>
    items
      .filter(test)
      .map((item) => ({ item: item.item, rank: rankOf(item, needle, search) }))
      .sort((a, b) => a.rank - b.rank || Number(home(b.item)) - Number(home(a.item)))
      .map((item) => item.item);
  return {
    contacts: pick(index.contacts, () => false),
    websites: pick(index.websites, () => false),
    offices: pick(index.offices, (office) => office.district === sources.district),
  };
}

const count = (found: Found) =>
  found.contacts.length + found.websites.length + found.offices.length;

const NOTHING: Found = { contacts: [], websites: [], offices: [] };

/* ------------------------------------------------------------------ search */

export function searchDirectory(query: string, sources: DirectorySources): DirectoryResults {
  const search = readQuery(query);
  if (search.length === 0) return { ...NOTHING, needs: [], closest: false };
  const strong = search.filter((word) => !word.weak);
  const wanted = strong.length > 0 ? strong : search;

  const needs = searchNeeds(search, sources);
  const whole = needs.some((item) => item.whole);
  let names = searchNames(search, sources, (item) => wanted.every((word) => has(word, item)));
  let closest = false;
  // Only filler so far ("how do I"): the question is still being typed.
  const asked = search.some((word) => !word.forms.some((form) => FILLER.has(form)));
  if (count(names) === 0 && !whole && asked) {
    // Spelt another way, then part of the question.
    closest = true;
    names = searchNames(search, sources, (item) =>
      wanted.every((word) => has(word, item) || sameSound(word, item)),
    );
    if (count(names) === 0 && needs.length === 0 && wanted.length > 1) {
      names = searchNames(search, sources, (item) => wanted.some((word) => has(word, item)));
    }
  }

  // What a need already shows isn't listed again under it.
  const shown = needs.filter((item) => item.whole || count(names) === 0).map((item) => item.found);
  const unseen = <T>(items: T[], of: (found: Found) => T[]) => {
    const seen = new Set(shown.flatMap(of));
    return items.filter((item) => !seen.has(item));
  };
  const once: NeedFound[] = [];
  for (const found of shown) {
    const fresh = {
      need: found.need,
      contacts: found.contacts.filter((c) => !once.some((o) => o.contacts.includes(c))),
      websites: found.websites.filter((w) => !once.some((o) => o.websites.includes(w))),
      offices: [...new Set(found.offices)].filter((x) => !once.some((o) => o.offices.includes(x))),
    };
    if (count(fresh) > 0) once.push(fresh);
  }
  return {
    needs: once,
    contacts: unseen(names.contacts, (found) => found.contacts),
    websites: unseen(names.websites, (found) => found.websites),
    offices: unseen(names.offices, (found) => found.offices),
    closest: closest && once.length + count(names) > 0,
  };
}

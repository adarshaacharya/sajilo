import { WEEKDAYS_NE_LONG } from "../../../shared/lib/weekdays";
import type { AssistantSetting } from "../../../types/api/AssistantSetting";
import type { AssistantWatch } from "../../../types/api/AssistantWatch";
import type { PlanTime } from "../../../types/api/PlanTime";
import type { RashifalPeriod } from "../../../types/api/RashifalPeriod";
import type { WeatherCondition } from "../../../types/api/WeatherCondition";

/**
 * What the assistant says aloud: always Nepali, whatever language Sajilo is
 * in, and shorter than what is on the screen beside it. Each line is what a
 * person would say when asked, a whole sentence with its verb, not the screen
 * read out. Every number and name in it is put there by the code around it.
 *
 * A number that could be an account, a phone or an identity card is never
 * said: others may be listening. Only a short public one is, such as the
 * police's.
 */

/** A day, as much of it as is said. */
export interface SaidDay {
  /** Days from today; negative for one gone by. */
  away: number;
  weekday: number;
  /** In Nepali: पुस. */
  month: string;
  day: number;
  year: number;
}

const NEAR: Record<number, string> = {
  [-2]: "अस्ति",
  [-1]: "हिजो",
  0: "आज",
  1: "भोलि",
  2: "पर्सि",
};

/** So far off that the month alone could be meant for another year. */
const FAR_OFF_DAYS = 180;

/** "पुस १५ गते, बुधबार", with the year where it could be mistaken. */
function dateWords({ away, weekday, month, day, year }: SaidDay): string {
  const which = Math.abs(away) > FAR_OFF_DAYS ? `${year} साल ` : "";
  return `${which}${month} ${day} गते, ${WEEKDAYS_NE_LONG[weekday] ?? ""}`;
}

/** "भोलि पुस १५ गते, बुधबार". */
function dayWords(day: SaidDay): string {
  const near = NEAR[day.away];
  return `${near ? `${near} ` : ""}${dateWords(day)}`;
}

/** How long there is to wait, where "tomorrow" doesn't say it already. */
const daysToGo = (away: number) => (away > 2 ? ` अझै ${away} दिन बाँकी छ।` : "");

/** "बेलुका ५ बजेर १० मिनेट": how a clock is read out, never "17:10". */
export function clockWords({ hour, minute }: PlanTime, after = ""): string {
  const part =
    hour < 4 ? "राति" : hour < 12 ? "बिहान" : hour < 17 ? "दिउँसो" : hour < 20 ? "बेलुका" : "राति";
  const twelve = hour % 12 || 12;
  return minute === 0
    ? `${part} ${twelve} बजे${after}`
    : `${part} ${twelve} बजेर ${minute} मिनेट${after}`;
}

/** The English months, written out: not every computer has them in Nepali. */
export const ENGLISH_MONTHS = [
  "जनवरी",
  "फेब्रुअरी",
  "मार्च",
  "अप्रिल",
  "मे",
  "जुन",
  "जुलाई",
  "अगस्ट",
  "सेप्टेम्बर",
  "अक्टोबर",
  "नोभेम्बर",
  "डिसेम्बर",
];

/** A title without any long number in it. */
export function withoutNumbers(title: string): string {
  return title
    .replace(/[\d०-९](?:[\s/-]?[\d०-९]){4,}/g, " ")
    .replace(/\s+/g, " ")
    .trim();
}

/** "माइनस २ डिग्री". */
const degrees = (value: number) => {
  const whole = Math.round(value);
  return `${whole < 0 ? "माइनस " : ""}${Math.abs(whole)}`;
};

/** The sky as it is, and as it will be. */
const SKY: Record<WeatherCondition, { now: string; ahead: string }> = {
  clear: { now: "मौसम खुला छ", ahead: "मौसम खुला हुन्छ" },
  partlyCloudy: { now: "आंशिक बदली छ", ahead: "आंशिक बदली हुन्छ" },
  overcast: { now: "बादल लागेको छ", ahead: "बादल लाग्छ" },
  fog: { now: "कुहिरो लागेको छ", ahead: "कुहिरो लाग्छ" },
  drizzle: { now: "सिमसिम पानी परिरहेको छ", ahead: "सिमसिम पानी पर्छ" },
  rain: { now: "पानी परिरहेको छ", ahead: "पानी पर्छ" },
  showers: { now: "पानी परिरहेको छ", ahead: "पानी पर्छ" },
  snow: { now: "हिउँ परिरहेको छ", ahead: "हिउँ पर्छ" },
  thunderstorm: { now: "चट्याङसहित पानी परिरहेको छ", ahead: "चट्याङसहित पानी पर्छ" },
  unknown: { now: "", ahead: "" },
};

/** When an index was what it is said to be. */
export type SaidSession =
  | { is: "open" }
  /** The day it closed on: "हिजो", "डिसेम्बर 28 मा". */
  | { is: "closed"; on: string }
  /** Seen while it was open, and not since. */
  | { is: "seen"; at: string };

/** "3 लाख 6 हजार 800": how a large number is said, in whole ones. */
function inWords(amount: number): string {
  let left = Math.round(Math.abs(amount));
  const parts: string[] = [];
  for (const [size, name] of [
    [10_000_000, "करोड"],
    [100_000, "लाख"],
    [1000, "हजार"],
  ] as const) {
    if (left >= size) parts.push(`${Math.floor(left / size)} ${name}`);
    left %= size;
  }
  if (left > 0 || parts.length === 0) parts.push(String(left));
  return parts.join(" ");
}

const money = (amount: number) => `${inWords(amount)} रुपैयाँ`;

/** "152 रुपैयाँ 39 पैसा", while the sum is small enough for it to matter. */
function withPaisa(amount: number): string {
  const paisa = Math.round(amount * 100);
  if (amount >= 1000 || paisa % 100 === 0) return money(amount);
  return `${Math.floor(paisa / 100)} रुपैयाँ ${paisa % 100} पैसा`;
}

/** An amount someone named, which may be a half: "2.5". */
const much = (amount: number) =>
  Number.isInteger(amount) ? inWords(amount) : String(Math.round(amount * 100) / 100);

/** The same for what was worked out: 0.0625 is not nothing. */
const muchOrLittle = (amount: number) =>
  amount < 1 ? String(Number(amount.toPrecision(2))) : much(amount);

const DIGITS = ["शून्य", "एक", "दुई", "तीन", "चार", "पाँच", "छ", "सात", "आठ", "नौ"];

/** A number to dial, as people say it: 100 whole, 1145 digit by digit. `null`
 * when it is too long to keep. */
function dialled(number: string): string | null {
  if (/^[1-9]\d\d$/.test(number)) return number;
  if (!/^\d{4}$/.test(number)) return null;
  return [...number].map((digit) => DIGITS[Number(digit)]).join(" ");
}

const CURRENCIES: Record<string, string> = {
  INR: "भारतीय रुपैयाँ",
  USD: "अमेरिकी डलर",
  EUR: "युरो",
  GBP: "ब्रिटिस पाउन्ड",
  CHF: "स्विस फ्र्याङ्क",
  AUD: "अस्ट्रेलियन डलर",
  CAD: "क्यानेडियन डलर",
  SGD: "सिंगापुर डलर",
  JPY: "जापानी येन",
  CNY: "चिनियाँ युआन",
  SAR: "साउदी रियाल",
  QAR: "कतारी रियाल",
  THB: "थाई भाट",
  AED: "युएई दिराम",
  MYR: "मलेसियन रिङ्गेट",
  KRW: "कोरियन वन",
  SEK: "स्विडिस क्रोनर",
  DKK: "डेनिस क्रोनर",
  HKD: "हङकङ डलर",
  KWD: "कुवेती दिनार",
  BHD: "बहराइन दिनार",
  OMR: "ओमानी रियाल",
};

/** As much as is listened to: two whole sentences, or one long one. */
const LISTENED_TO = 220;
const SENTENCES = 2;
function opening(text: string): string {
  let said = "";
  for (const sentence of text.split(/(?<=।)\s*/).slice(0, SENTENCES)) {
    if (said && said.length + sentence.length > LISTENED_TO) break;
    said = `${said} ${sentence}`.trim();
  }
  return said;
}

const PERIODS: Record<RashifalPeriod, string> = {
  daily: "आज",
  weekly: "यो साता",
  monthly: "यो महिना",
  yearly: "यो वर्ष",
};

/** "26 अङ्क बढेर ", "" where nothing changed. */
const movedBy = (by: string, change: number) => `${by} ${change > 0 ? "बढेर" : "घटेर"} `;

/** One line of a list, ready to have the next one after it. */
const withoutStop = (title: string) => title.replace(/[।.?!\s]+$/, "");

interface SaidPlan {
  title: string;
  time: PlanTime | null;
  /** Null where the day has been said already. */
  day: SaidDay | null;
}

export const spoken = {
  /** `where` is empty for the time here, which goes by itself. */
  time: (time: PlanTime, where: string) => {
    const now =
      time.minute === 0
        ? `${clockWords(time).replace(/ बजे$/, "")} बज्यो`
        : `${clockWords(time)} भयो`;
    return `${where} अहिले ${now}।`.trim();
  },
  /** Today's date is what most ask for, so a plain day off is only spoken of
   * when there is one; of another day it is often the question itself. */
  day: (day: SaidDay, holiday: string | boolean | null) => {
    const past = day.away < 0;
    const near = NEAR[day.away];
    const is = past ? "थियो" : near ? "हो" : "पर्छ";
    const off =
      typeof holiday === "string"
        ? ` ${withoutStop(holiday)}को सार्वजनिक बिदा ${past ? "थियो" : "छ"}।`
        : holiday
          ? ` बिदाको दिन ${past ? "थियो" : "हो"}।`
          : holiday === null || day.away === 0
            ? ""
            : ` बिदा ${past ? "थिएन" : "छैन"}।`;
    return `${near ? `${near} ` : ""}${dateWords(day)} ${is}।${off}`;
  },
  festival: (name: string, day: SaidDay) => {
    const near = NEAR[day.away];
    return near
      ? `${name} ${near} हो, ${dateWords(day)}।`
      : `${name} ${dateWords(day)} पर्छ।${daysToGo(day.away)}`;
  },
  festivalNotPublished: (name: string) => `${name} कहिले पर्छ, अर्को वर्षको पात्रो आएपछि मात्र थाहा हुन्छ।`,
  festivalUnknown: "यो मैले पात्रोमा भेटिनँ।",
  electricity: (amount: number, daysLeft: number | null) =>
    `बिजुलीको बिल ${money(amount)} तिर्न बाँकी छ।${
      daysLeft === null || daysLeft < 0
        ? ""
        : daysLeft === 0
          ? " आज अन्तिम दिन हो।"
          : ` अझै ${daysLeft} दिन समय छ।`
    }`,
  electricityPaid: "बिजुलीको सबै बिल तिरिसक्नुभएको छ।",
  internet: (daysLeft: number) =>
    daysLeft < 0
      ? "इन्टरनेटको म्याद सकिसक्यो।"
      : daysLeft === 0
        ? "इन्टरनेटको म्याद आज सकिन्छ।"
        : `इन्टरनेट अझै ${daysLeft} दिन चल्छ।`,
  noBill: "तपाईंले यो बिल अझै थप्नुभएको छैन।",
  /** An old number is never said as today's. */
  nepse: (value: number, change: number, when: SaidSession) => {
    const points = Math.round(Math.abs(change));
    const moved = points === 0 ? "" : movedBy(`${points} अङ्क`, change);
    const at = `${moved}${Math.round(value)}`;
    switch (when.is) {
      case "open":
        return `नेप्से अहिले ${at} मा छ।`;
      case "closed":
        return `नेप्से ${when.on} ${at} मा बन्द भयो।`;
      case "seen":
        return `मैले पछिल्लो पटक हेर्दा, ${when.at}, नेप्से ${at} मा थियो।`;
    }
  },
  /** `high` only while the day can still reach it. */
  weatherNow: (
    place: string,
    { degrees: now, high, sky }: { degrees: number; high: number | null; sky: WeatherCondition },
    old: boolean,
  ) => {
    if (old) return `मैले पछिल्लो पटक हेर्दा ${place}मा ${degrees(now)} डिग्री थियो।`;
    const is = SKY[sky].now;
    return `${place}मा अहिले ${is ? `${is}, ` : ""}${degrees(now)} डिग्री${is ? "" : " छ"}।${
      high === null ? "" : ` आज ${degrees(high)} डिग्रीसम्म पुग्छ।`
    }`;
  },
  weatherOn: (
    place: string,
    { away, weekday }: SaidDay,
    {
      high,
      low,
      sky,
      rain,
    }: { high: number; low: number; sky: WeatherCondition; rain: number | null },
  ) => {
    const will = SKY[sky].ahead;
    return `${NEAR[away] ?? WEEKDAYS_NE_LONG[weekday] ?? ""} ${place}मा ${will ? `${will}, ` : ""}${degrees(low)} देखि ${degrees(high)} डिग्रीसम्म।${
      rain === null ? "" : ` पानी पर्ने सम्भावना ${Math.round(rain)} प्रतिशत छ।`
    }`;
  },
  noWeatherThere: "त्यहाँको मौसम मलाई थाहा छैन।",
  beyondForecast: "त्यति पछिको मौसम अहिले नै भन्न सकिँदैन।",
  notReached: "अहिले जानकारी ल्याउन सकिनँ। इन्टरनेट चलेको छ कि हेर्नुहोस्।",
  /** Goes before a number that is no longer fresh. */
  lastKnown: (when: string) => `नयाँ जानकारी आएको छैन, यो ${when}को हो।`,
  noPrice: "यसको भाउ मलाई थाहा छैन।",
  metal: (name: string, amount: number, unit: "tola" | "gram", worth: number) =>
    `${much(amount)} ${unit === "tola" ? "तोला" : "ग्राम"} ${name}को ${money(worth)} पर्छ।`,
  fuel: (name: string, cylinder: boolean, price: number) =>
    `${cylinder ? "एउटा" : "एक लिटर"} ${name}को ${money(price)} पर्छ।`,
  forex: (currency: string, amount: number, fromRupees: boolean, worth: number) => {
    const name = CURRENCIES[currency] ?? "";
    return fromRupees
      ? `${money(amount)}को ${worth < 10 ? much(worth) : inWords(worth)} ${name} आउँछ।`
      : `${much(amount)} ${name}को ${withPaisa(worth)} पर्छ।`;
  },
  /** Without the company: its English name would be read out wrong, and it is
   * on the screen. */
  share: (price: number, change: number) => {
    const by = Math.round(Math.abs(change));
    return by === 0
      ? `यो शेयरको भाउ ${money(price)} छ।`
      : `यो शेयरको भाउ ${movedBy(money(by), change)}${money(price)} पुग्यो।`;
  },
  /** `period` is null for a reading that isn't of now. */
  rashifal: (sign: string, period: RashifalPeriod | null, reading: string) =>
    `${sign} राशिको ${period ? `${PERIODS[period]}को ` : ""}राशिफल यस्तो छ। ${opening(reading)}`,
  noSign: "पहिले राशिफल पेजमा आफ्नो राशि छान्नुहोस्।",
  nextHoliday: (name: string, day: SaidDay) => {
    const near = NEAR[day.away];
    return near
      ? `${near} ${name}को बिदा हो।`
      : `अर्को बिदा ${name}को हो, ${dateWords(day)}।${daysToGo(day.away)}`;
  },
  plans: (day: SaidDay | null, count: number, first: SaidPlan[]) => {
    const when = day ? `${NEAR[day.away] ?? dateWords(day)} ` : "";
    if (count === 0) return `${when}कुनै योजना छैन।`;
    const [one, two] = first.map(({ title, time, day: on }) =>
      [on && (NEAR[on.away] ?? dateWords(on)), time && clockWords(time), withoutNumbers(title)]
        .filter(Boolean)
        .join(" "),
    );
    if (count === 1) return `${when}एउटा योजना छ, ${one}।`;
    return `${when}${count} वटा योजना छन्। ${count > 2 ? "पहिला " : ""}${one}, अनि ${two}।`;
  },
  contact: (name: string, number: string, count: number, closest: boolean, handles?: string) => {
    const short = dialled(number);
    const whose = closest
      ? `सायद ${name} खोज्नुभएको हो। त्यसको`
      : `${handles ? `${handles}का लागि ` : ""}${name}को`;
    return short
      ? `${whose} नम्बर ${short} हो।`
      : `${whose} नम्बर ${count > 1 ? "र अरू नम्बर स्क्रिनमा छन्" : "स्क्रिनमा छ"}।`;
  },
  website: (count: number, noNumber: boolean) =>
    `${noNumber ? "नम्बर त छैन, तर वेबसाइट छ। " : ""}${count > 1 ? "कुन वेबसाइट खोलूँ" : noNumber ? "खोलूँ" : "वेबसाइट खोलूँ"}?`,
  noContact: "यो मैले भेटिनँ।",
  conversion: (value: number, from: string, worth: number, to: string) =>
    `${muchOrLittle(value)} ${from} भनेको ${muchOrLittle(worth)} ${to} हो।`,
  vat: (added: boolean, answer: number, vat: number) =>
    `भ्याट ${added ? "जोड्दा" : "हटाउँदा"} ${withPaisa(answer)} हुन्छ। भ्याट मात्र ${withPaisa(vat)} हो।`,
  interest: (interest: number, total: number) =>
    `ब्याज ${withPaisa(interest)} हुन्छ। साँवासहित जम्मा ${withPaisa(total)}।`,
  /** The first three that are in Nepali; the voice can't read the others. */
  news: (titles: string[], count: number) => {
    if (count === 0) return "यसबारे अहिले कुनै समाचार छैन।";
    const [first, ...others] = titles.slice(0, 3).map(withoutStop);
    if (!first) return "समाचार स्क्रिनमा छन्।";
    return [`${first}।`, ...others.map((title) => `अर्को समाचार, ${title}।`)].join(" ");
  },
  /** Asks; nothing is saved by hearing it. */
  savePlan: (title: string, day: SaidDay, time: PlanTime | null) =>
    `${withoutNumbers(title)}, ${dayWords(day)}${time ? `, ${clockWords(time)}` : ""}। सेभ गरूँ?`,
  /** `time` only where the plan is put on another one. */
  movePlan: (title: string, to: { day: SaidDay; time: PlanTime | null }[]) => {
    const [only, ...others] = to;
    const name = withoutNumbers(title);
    if (!only) return name;
    if (others.length > 0) return `${name} कुन ${only.time ? "समयमा" : "दिनमा"} सारूँ?`;
    return only.time
      ? `${name}, ${dayWords(only.day)}, ${clockWords(only.time)}। यो समयमा सारूँ?`
      : `${name}, ${dayWords(only.day)}। यो दिनमा सारूँ?`;
  },
  removePlan: (title: string, day: SaidDay) =>
    `${withoutNumbers(title)}, ${dayWords(day)}। यो योजना हटाऊँ?`,
  tickPlan: (title: string, day: SaidDay) =>
    `${withoutNumbers(title)}, ${dayWords(day)}। यो काम सकियो?`,
  /** Not the words themselves: they can be a password. */
  addNote: "यो नोटमा लेखूँ?",
  /** Nor this, ever. */
  saveNumber: "यो नम्बर ठीक छ? सेभ गरूँ?",
  numbers: (count: number) =>
    count > 1 ? "नम्बरहरू यहाँ छन्। हेर्न थिच्नुहोस्।" : "नम्बर यहाँ छ। हेर्न थिच्नुहोस्।",
  payBill: (title: string, due: SaidDay | null) =>
    `${withoutNumbers(title)}${due ? `, ${dayWords(due)}को` : ""}। यो तिरिसक्नुभयो?`,
  logWater: (glasses: number, back: boolean) =>
    back ? `${glasses} गिलास पानी हटाऊँ?` : `${glasses} गिलास पानी थपूँ?`,
  waterToday: (ml: number) =>
    ml === 0
      ? "आज अहिलेसम्म पानी पिएको लेखिएको छैन।"
      : `आज अहिलेसम्म ${[
          ml >= 1000 && `${Math.floor(ml / 1000)} लिटर`,
          ml % 1000 > 0 && `${ml % 1000} मिलिलिटर`,
        ]
          .filter(Boolean)
          .join(" ")} पानी पिउनुभयो।`,
  changeSetting: (setting: AssistantSetting) => {
    if (setting.kind !== "set") return "यसो गरूँ?";
    const { to } = setting;
    if (to.kind !== "hours") return "यो सेटिङ बदलूँ?";
    return `${clockWords(to.from)}देखि ${clockWords(to.to)}सम्म राखूँ?`;
  },
  /** A name in English letters would be read out wrong. */
  playRadio: (name: string) =>
    /[a-z]/i.test(name) ? "हुन्छ, रेडियो बजाउँदै छु।" : `हुन्छ, ${name} बजाउँदै छु।`,
  stopRadio: "रेडियो बन्द छ।",
  watch: (action: AssistantWatch) =>
    ({
      start: "हुन्छ, स्टपवाच सुरु गरेँ।",
      pause: "हुन्छ, स्टपवाच रोकेँ।",
      lap: "हुन्छ।",
      reset: "हुन्छ, स्टपवाच रिसेट गरेँ।",
    })[action],
  resetWatch: "स्टपवाचको समय मेटिन्छ। रिसेट गरूँ?",
  priceAlert: (price: number, below: boolean) =>
    `${withPaisa(price)}${below ? " भन्दा तल झरे" : " भन्दा माथि गए"} खबर गरूँ?`,
  alertSet: "हुन्छ, खबर गर्छु।",
  done: "हुन्छ।",
  changed: "हुन्छ, बदलेँ।",
  already: "यो पहिल्यै यस्तै छ।",
  saved: "हुन्छ, सेभ गरेँ।",
  removed: "हुन्छ, हटाएँ।",
  ticked: "ठीक छ, यो काम सकियो।",
  paid: "ठीक छ, यो तिरिसकियो।",
  noted: "हुन्छ, नोटमा लेखेँ।",
  moved: "हुन्छ, सारेँ।",
  which: "यीमध्ये कुन चाहिन्छ?",
  perhaps: "यो भन्न खोज्नुभएको हो?",
  whichPlace: "कुन ठाउँ भन्नुभएको?",
  whichBill: "कुन बिल हेरूँ?",
  unknownPlace: "त्यो ठाउँ मैले चिनिनँ।",
  onPage: "त्यो सजिलोको पेजमा हेर्न सकिन्छ।",
  changedOnPage: "त्यो सजिलोको पेजबाट गर्न सकिन्छ।",
  noPlan: "त्यो नामको योजना मैले भेटिनँ।",
  several: "एक पटकमा एउटा मात्र सोध्नुहोस्।",
  help: "तपाईं मलाई यस्ता कुरा सोध्न सक्नुहुन्छ।",
  rest: "बाँकी कुरा मैले बुझिनँ, छुट्टै सोध्नुहोस् है।",
  unclear: "माफ गर्नुहोस्, मैले बुझिनँ।",
  beyond: "यो काम म अहिले गर्न सक्दिनँ।",
  failed: "केही गडबड भयो। फेरि एक पटक भन्नुहोस्।",
};

import { WEEKDAYS_NE_LONG } from "../../../shared/lib/weekdays";
import type { PlanTime } from "../../../types/api/PlanTime";

/**
 * What the assistant says aloud: always Nepali, whatever language Sajilo is
 * in, and shorter than what is on the screen beside it. A number that could
 * be an account, a phone or an identity card is never said: others may be
 * listening. Only a short public one is, such as the police's.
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

/** "भोलि बुधबार, पुस १५ गते". */
function dayWords({ away, weekday, month, day }: SaidDay): string {
  const near = NEAR[away];
  return `${near ? `${near} ` : ""}${WEEKDAYS_NE_LONG[weekday] ?? ""}, ${month} ${day} गते`;
}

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

/** What the sky is like, on a day. */
interface SaidWeather {
  high: number;
  low: number;
  sky: string;
}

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
/** A number to dial, digit by digit; `null` when it is too long to keep. */
const dialled = (number: string) =>
  /^\d{3,4}$/.test(number) ? [...number].map((digit) => DIGITS[Number(digit)]).join(" ") : null;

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

/** As much as is listened to: whole sentences, and always one. */
const LISTENED_TO = 220;
function opening(text: string): string {
  let said = "";
  for (const sentence of text.split(/(?<=।)\s*/)) {
    if (said && said.length + sentence.length > LISTENED_TO) break;
    said = `${said} ${sentence}`.trim();
  }
  return said;
}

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
  day: (day: SaidDay, holiday: string | boolean | null) => {
    const off =
      typeof holiday === "string"
        ? ` ${holiday}, सार्वजनिक बिदा।`
        : holiday === null
          ? ""
          : holiday
            ? " बिदाको दिन।"
            : " बिदा छैन।";
    return `${dayWords(day)}, ${day.year} साल।${off}`;
  },
  festival: (name: string, day: SaidDay) =>
    `${name} ${dayWords(day)}${day.away > 2 ? `, अबको ${day.away} दिनमा` : ""}।`,
  festivalNotPublished: (name: string) => `${name} कहिले हो, अर्को वर्षको पात्रो आएपछि थाहा हुन्छ।`,
  festivalUnknown: "यो पात्रोमा भेटिएन।",
  electricity: (amount: number, daysLeft: number | null) =>
    `बिजुलीको बिल ${money(amount)} तिर्न बाँकी छ।${
      daysLeft === null ? "" : daysLeft === 0 ? " आज अन्तिम दिन।" : ` ${daysLeft} दिन बाँकी।`
    }`,
  electricityPaid: "बिजुलीको बिल सबै तिरिसकेको छ।",
  internet: (daysLeft: number) =>
    daysLeft < 0
      ? "इन्टरनेटको म्याद सकियो।"
      : daysLeft === 0
        ? "इन्टरनेटको म्याद आज सकिन्छ।"
        : `इन्टरनेट अझै ${daysLeft} दिन चल्छ।`,
  noBill: "यो बिल अझै राखिएको छैन।",
  /** `when` is "now" while the exchange is open, else when it was last true:
   * an old number is never said as today's. */
  nepse: (value: number, change: number, when: string) => {
    const points = Math.round(Math.abs(change));
    const went = points === 0 ? "" : ` ${points} अङ्कले ${change > 0 ? "बढेको" : "घटेको"}।`;
    return when === "now"
      ? `नेप्से अहिले ${Math.round(value)} अङ्कमा छ।${went}`
      : `पछिल्लो पटक, ${when}, नेप्से ${Math.round(value)} अङ्कमा थियो।${went}`;
  },
  weatherNow: (
    place: string,
    { degrees: now, high, low, sky }: SaidWeather & { degrees: number },
    old: boolean,
  ) =>
    `${old ? "पछिल्लो पटक हेर्दा, " : ""}${place}मा ${old ? "" : "अहिले "}${degrees(now)} डिग्री ${
      old ? "थियो" : "छ"
    }, ${sky}। अधिकतम ${degrees(high)}, न्यूनतम ${degrees(low)} डिग्री।`,
  weatherOn: (
    place: string,
    { away, weekday }: SaidDay,
    { high, low, sky, rain }: SaidWeather & { rain: number | null },
  ) =>
    `${place}मा ${NEAR[away] ?? WEEKDAYS_NE_LONG[weekday] ?? ""} ${sky}। अधिकतम ${degrees(high)}, न्यूनतम ${degrees(low)} डिग्री।${
      rain === null ? "" : ` पानी पर्ने सम्भावना ${Math.round(rain)} प्रतिशत।`
    }`,
  noWeatherThere: "त्यहाँको मौसम मसँग छैन।",
  beyondForecast: "त्यति टाढाको मौसम थाहा छैन।",
  notReached: "अहिले ल्याउन सकिनँ। इन्टरनेट हेर्नुहोस्।",
  /** Goes before a number that is no longer fresh. */
  lastKnown: (when: string) => `नयाँ आएको छैन, ${when}को हो।`,
  noPrice: "यसको भाउ मसँग छैन।",
  metal: (name: string, amount: number, unit: "tola" | "gram", worth: number) =>
    `${name} ${much(amount)} ${unit === "tola" ? "तोला" : "ग्राम"}को ${money(worth)}।`,
  fuel: (name: string, cylinder: boolean, price: number) =>
    `${name} ${cylinder ? "एउटाको" : "एक लिटरको"} ${money(price)}।`,
  forex: (currency: string, amount: number, fromRupees: boolean, worth: number) => {
    const name = CURRENCIES[currency] ?? "";
    return fromRupees
      ? `${money(amount)}को ${worth < 10 ? much(worth) : inWords(worth)} ${name}।`
      : `${much(amount)} ${name}को ${withPaisa(worth)}।`;
  },
  /** Without the company: its English name would be read out wrong, and it is
   * on the screen. */
  share: (price: number, change: number) => {
    const by = Math.round(Math.abs(change));
    return `यो शेयरको भाउ ${money(price)}।${
      by === 0 ? "" : ` ${money(by)}ले ${change > 0 ? "बढेको" : "घटेको"}।`
    }`;
  },
  rashifal: (sign: string, reading: string) => `${sign} राशि। ${opening(reading)}`,
  noSign: "पहिले राशिफल पेजमा आफ्नो राशि छान्नुहोस्।",
  nextHoliday: (name: string, day: SaidDay) =>
    `अर्को बिदा ${name}, ${dayWords(day)}${day.away > 2 ? `, अबको ${day.away} दिनमा` : ""}।`,
  plans: (day: SaidDay | null, count: number, first: SaidPlan[]) => {
    const when = day ? (NEAR[day.away] ?? dayWords(day)) : "";
    if (count === 0) return `${when} कुनै योजना छैन।`.trim();
    const some = first
      .slice(0, 2)
      .map(({ title, time, day: on }) =>
        [on && (NEAR[on.away] ?? dayWords(on)), time && clockWords(time), withoutNumbers(title)]
          .filter(Boolean)
          .join(" "),
      );
    return `${when} ${count} वटा योजना छ${count > 1 ? "न्" : ""}। ${some.join("। ")}।`.trim();
  },
  contact: (name: string, number: string, count: number, closest: boolean, handles?: string) => {
    const digits = dialled(number);
    const near = closest ? "ठ्याक्कै त्यो भेटिएन। नजिकको, " : handles ? `${handles}: ` : "";
    return digits
      ? `${near}${name}को नम्बर ${digits}।`
      : `${near}${name}को नम्बर ${count > 1 ? "र अरू " : ""}स्क्रिनमा छ।`;
  },
  website: (count: number, noNumber: boolean) =>
    `${noNumber ? "नम्बर छैन, तर वेबसाइट छ। " : ""}${count > 1 ? "कुन" : "यो"} वेबसाइट खोलूँ?`,
  noContact: "यो मसँग छैन।",
  conversion: (value: number, from: string, worth: number, to: string) =>
    `${muchOrLittle(value)} ${from} भनेको ${muchOrLittle(worth)} ${to}।`,
  vat: (added: boolean, answer: number, vat: number) =>
    `भ्याट ${added ? "जोडेर" : "बाहेक"} ${withPaisa(answer)}। भ्याट ${withPaisa(vat)}।`,
  interest: (interest: number, total: number) =>
    `ब्याज ${withPaisa(interest)}। साँवासहित ${withPaisa(total)}।`,
  /** The first three that are in Nepali; the voice can't read the others. */
  news: (titles: string[], count: number) =>
    count === 0
      ? "यसबारे अहिले समाचार छैन।"
      : titles.length === 0
        ? "समाचार स्क्रिनमा छन्।"
        : `${titles
            .slice(0, 3)
            .map((title) => title.replace(/[।.?!\s]+$/, ""))
            .join("। ")}।`,
  /** Asks; nothing is saved by hearing it. */
  savePlan: (title: string, day: SaidDay, time: PlanTime | null) =>
    `${withoutNumbers(title)}, ${dayWords(day)}${time ? `, ${clockWords(time)}` : ""}। सेभ गरौँ?`,
  movePlan: (title: string, days: SaidDay[]) => {
    const [only, ...others] = days;
    const name = withoutNumbers(title);
    return only && others.length === 0
      ? `${name}, ${dayWords(only)}मा सारौँ?`
      : `${name} कुन दिनमा सारौँ?`;
  },
  removePlan: (title: string, day: SaidDay) =>
    `${withoutNumbers(title)}, ${dayWords(day)}। यो योजना हटाऊँ?`,
  tickPlan: (title: string, day: SaidDay) =>
    `${withoutNumbers(title)}, ${dayWords(day)}। सकियो भनेर चिन्ह लगाऊँ?`,
  /** Not the words themselves: they can be a password. */
  addNote: "यो नोटमा राखूँ?",
  payBill: (title: string, due: SaidDay | null) =>
    `${withoutNumbers(title)}${due ? `, ${dayWords(due)}को` : ""}। तिरेको चिन्ह लगाऊँ?`,
  logWater: (glasses: number, back: boolean) =>
    back ? `${glasses} गिलास पानी हटाऊँ?` : `${glasses} गिलास पानी थपूँ?`,
  waterToday: (ml: number) =>
    ml === 0
      ? "आज पानी पिएको लेखिएको छैन।"
      : `आज ${[
          ml >= 1000 && `${Math.floor(ml / 1000)} लिटर`,
          ml % 1000 > 0 && `${ml % 1000} मिलिलिटर`,
        ]
          .filter(Boolean)
          .join(" ")} पानी पिइयो।`,
  saved: "सेभ भयो।",
  removed: "हटाइयो।",
  ticked: "चिन्ह लगाइयो।",
  noted: "नोटमा राखियो।",
  moved: "सारियो।",
  which: "कुन चाहिन्छ?",
  perhaps: "के यो भन्नुभएको हो?",
  whichPlace: "कुन ठाउँ?",
  whichBill: "कुन बिल?",
  unknownPlace: "त्यो ठाउँ मैले चिनिनँ।",
  onPage: "यो सजिलोको पेजमा छ।",
  noPlan: "त्यो नामको योजना भेटिएन।",
  several: "एक पटकमा एउटा मात्र भन्नुहोस्।",
  help: "मलाई यस्ता कुरा सोध्न सक्नुहुन्छ।",
  unclear: "मैले बुझिनँ।",
  beyond: "यो काम म अझै गर्न सक्दिनँ।",
  failed: "केही बिग्रियो। फेरि प्रयास गर्नुहोस्।",
};

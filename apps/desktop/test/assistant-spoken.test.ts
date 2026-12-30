import { describe, expect, test } from "bun:test";
import { saidOn } from "../src/features/assistant/_lib/moment-text";
import {
  clockWords,
  type SaidDay,
  spoken,
  withoutNumbers,
} from "../src/features/assistant/_lib/spoken";

const TUESDAY: SaidDay = { away: 0, weekday: 2, month: "पुस", day: 14, year: 2083 };
const day = (away: number, weekday: number, of: number): SaidDay => ({
  ...TUESDAY,
  away,
  weekday,
  day: of,
});

describe("what the assistant says aloud", () => {
  test("a day, and whether it is off", () => {
    expect(spoken.day(TUESDAY, false)).toBe("आज पुस 14 गते, मंगलबार हो।");
    expect(spoken.day(TUESDAY, "ल्होसार")).toEndWith("हो। ल्होसारको सार्वजनिक बिदा छ।");
    expect(spoken.day(day(1, 3, 15), false)).toBe("भोलि पुस 15 गते, बुधबार हो। बिदा होइन।");
    expect(spoken.day(day(4, 6, 18), true)).toBe("पुस 18 गते, शनिबार पर्छ। बिदाको दिन हो।");
    expect(spoken.day(day(-1, 1, 13), "ल्होसार")).toBe(
      "हिजो पुस 13 गते, सोमबार थियो। ल्होसारको सार्वजनिक बिदा थियो।",
    );
    expect(spoken.day(TUESDAY, null)).toEndWith("हो।");
  });

  test("the year is said only of a day that is far off", () => {
    expect(spoken.day({ ...TUESDAY, away: 365, year: 2084 }, null)).toStartWith("2084 साल पुस");
    expect(spoken.festival("दशैं", day(40, 6, 24))).toBe(
      "दशैं पुस 24 गते, शनिबार पर्छ। अझै 40 दिन बाँकी छ।",
    );
    expect(spoken.nextHoliday("ल्होसार", day(1, 3, 15))).toBe("भोलि ल्होसारको बिदा हो।");
  });

  test("an old index is never said as today's", () => {
    expect(spoken.nepse(2585.04, 25.6, { is: "open" })).toBe("नेप्से अहिले 26 अङ्क बढेर 2585 मा छ।");
    expect(spoken.nepse(2585.04, -25.6, { is: "closed", on: "हिजो" })).toBe(
      "नेप्से हिजो 26 अङ्क घटेर 2585 मा बन्द भयो।",
    );
    expect(spoken.nepse(2585.04, 0.2, { is: "seen", at: "डिसेम्बर 28" })).toBe(
      "मैले पछिल्लो पटक हेर्दा, डिसेम्बर 28, नेप्से 2585 मा थियो।",
    );
    const at = (days: number) => new Date(Date.now() - days * 86_400_000).toISOString();
    expect([saidOn(at(0)), saidOn(at(1))]).toEqual(["आज", "हिजो"]);
    expect(saidOn("2026-12-01T09:15:00Z")).toBe("डिसेम्बर 1 मा");
  });

  test("the weather fits its sky, and an old one isn't of now", () => {
    const now = { degrees: 12, high: 19, sky: "clear" as const };
    expect(spoken.weatherNow("काठमाडौँ", now, false)).toBe(
      "काठमाडौँमा अहिले मौसम खुला छ, 12 डिग्री। आज 19 डिग्रीसम्म पुग्छ।",
    );
    expect(spoken.weatherNow("काठमाडौँ", { ...now, high: null, sky: "rain" }, false)).toBe(
      "काठमाडौँमा अहिले पानी परिरहेको छ, 12 डिग्री।",
    );
    expect(spoken.weatherNow("काठमाडौँ", now, true)).not.toContain("अहिले");
    expect(spoken.weatherNow("काठमाडौँ", { ...now, high: null, sky: "unknown" }, false)).toBe(
      "काठमाडौँमा अहिले 12 डिग्री छ।",
    );
    expect(
      spoken.weatherOn("पोखरा", day(1, 3, 15), { high: 19, low: -2, sky: "overcast", rain: 60 }),
    ).toBe("भोलि पोखरामा बादल लाग्छ, माइनस 2 देखि 19 डिग्रीसम्म। पानी पर्ने सम्भावना 60 प्रतिशत छ।");
  });

  test("plans are told, not listed", () => {
    const plan = (title: string, hour: number) => ({ title, time: { hour, minute: 0 }, day: null });
    const two = [plan("Dentist", 10), plan("आमालाई फोन", 17)];
    expect(spoken.plans(day(1, 3, 15), 0, [])).toBe("भोलि कुनै योजना छैन।");
    expect(spoken.plans(day(1, 3, 15), 1, two.slice(1))).toBe(
      "भोलि एउटा योजना छ, बेलुका 5 बजे आमालाई फोन।",
    );
    expect(spoken.plans(null, 2, two)).toBe(
      "2 वटा योजना छन्। बिहान 10 बजे Dentist, अनि बेलुका 5 बजे आमालाई फोन।",
    );
  });

  test("two sentences of a reading, whichever day it is of", () => {
    const reading = "एक छ। दुई छ। तीन छ।";
    expect(spoken.rashifal("कन्या", "daily", reading)).toBe(
      "कन्या राशिको आजको राशिफल यस्तो छ। एक छ। दुई छ।",
    );
    expect(spoken.rashifal("कन्या", null, reading)).toStartWith("कन्या राशिको राशिफल");
  });

  test("a clock as it is read out", () => {
    expect(clockWords({ hour: 17, minute: 0 })).toBe("बेलुका 5 बजे");
    expect(clockWords({ hour: 0, minute: 5 })).toBe("राति 12 बजेर 5 मिनेट");
    expect(spoken.time({ hour: 9, minute: 0 }, "")).toBe("अहिले बिहान 9 बज्यो।");
    expect(spoken.time({ hour: 12, minute: 30 }, "त्यहाँ")).toBe(
      "त्यहाँ अहिले दिउँसो 12 बजेर 30 मिनेट भयो।",
    );
  });

  test("a card is a question, never news", () => {
    const said = spoken.savePlan("आमालाई फोन", day(1, 3, 15), { hour: 17, minute: 0 });
    expect(said).toBe("आमालाई फोन, भोलि पुस 15 गते, बुधबार, बेलुका 5 बजे। सेभ गरूँ?");
    expect(spoken.movePlan("Dentist", [day(2, 4, 16)])).toEndWith("सारूँ?");
    expect(spoken.movePlan("Dentist", [day(2, 4, 16), day(8, 3, 22)])).toEndWith("सारूँ?");
  });

  test("no long number is said", () => {
    for (const title of [
      "नागरिकता 12-34-567890",
      "नागरिकता १२-०१-७५-०१२३४",
      "नागरिकता 98 4123 4567",
    ]) {
      expect(withoutNumbers(title)).toBe("नागरिकता");
      expect(spoken.savePlan(title, TUESDAY, null)).toStartWith("नागरिकता, ");
    }
    expect(withoutNumbers("Rent 15000 kotha 12")).toBe("Rent kotha 12");
    expect(withoutNumbers("कोठा 1204")).toBe("कोठा 1204");
  });
});

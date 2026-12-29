import { describe, expect, test } from "bun:test";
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
    expect(spoken.day(TUESDAY, false)).toBe("आज मंगलबार, पुस 14 गते, 2083 साल। बिदा छैन।");
    expect(spoken.day(TUESDAY, "ल्होसार")).toEndWith("साल। ल्होसार, सार्वजनिक बिदा।");
    expect(spoken.day(day(4, 6, 18), true)).toBe("शनिबार, पुस 18 गते, 2083 साल। बिदाको दिन।");
    expect(spoken.day(TUESDAY, null)).toEndWith("साल।");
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
    expect(said).toBe("आमालाई फोन, भोलि बुधबार, पुस 15 गते, बेलुका 5 बजे। सेभ गरौँ?");
    expect(spoken.movePlan("Dentist", [day(2, 4, 16)])).toEndWith("सारौँ?");
    expect(spoken.movePlan("Dentist", [day(2, 4, 16), day(8, 3, 22)])).toEndWith("सारौँ?");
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

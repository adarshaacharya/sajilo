import { describe, expect, test } from "bun:test";
import { sameByEar } from "../src/shared/lib/by-ear";

const pairs = (list: string) =>
  list
    .trim()
    .split(/\s*[|\n]\s*/)
    .map((pair) => pair.split(" ") as [string, string]);

describe("one word in two scripts", () => {
  test("English, as the voice writes it", () => {
    for (const [roman, nepali] of pairs(`
      police पुलिस | tourist टुरिस्ट | traffic ट्राफिक | ambulance एम्बुलेन्स | fire फायर
      brigade ब्रिगेड | hospital हस्पिटल | office अफिस | electricity इलेक्ट्रिसिटी
      authority अथोरिटी | child चाइल्ड | helpline हेल्पलाइन | women वुमन | ministry मिनिस्ट्री
      health हेल्थ | mental मेन्टल | missing मिसिङ | children चिल्ड्रेन | disaster डिजास्टर
      passport पासपोर्ट | visa भिसा | bank बैंक | bank ब्यांक | tax ट्याक्स | license लाइसेन्स
      cyber साइबर | security सेक्युरिटी | agency एजेन्सी | bus बस | school स्कुल`)) {
      expect(`${roman} ${sameByEar(roman, nepali)}`).toBe(`${roman} true`);
      expect(sameByEar(nepali, roman)).toBe(true);
    }
  });

  test("Nepali, as people type it", () => {
    for (const [roman, nepali] of pairs(`
      prahari प्रहरी | damkal दमकल | swasthya स्वास्थ्य | mantralaya मन्त्रालय | sarkar सरकार
      paryatak पर्यटक | nagarpalika नगरपालिका | bidyut विद्युत् | vidyut विद्युत | mahila महिला`)) {
      expect(`${roman} ${sameByEar(roman, nepali)}`).toBe(`${roman} true`);
    }
  });
});

test("two words are not one", () => {
  for (const [roman, nepali] of pairs(`
    police प्रहरी | police पलेस | police पोलियो | police पालिका | office पैसा | phone पनि
    visa बीस | home हामी | fire फेरि | bank बैंसी | bus बास | death दुई | card करोड
    traffic ट्राफी | tourist टेरेसा | fuel पुल | child चल्यो`)) {
    expect(`${roman} ${nepali} ${sameByEar(roman, nepali)}`).toBe(`${roman} ${nepali} false`);
  }
  // In one script they are compared as they are written.
  expect(sameByEar("police", "polis")).toBe(false);
  expect(sameByEar("पुलिस", "पुलीस")).toBe(false);
});

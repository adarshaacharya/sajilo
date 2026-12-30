import { describe, expect, test } from "bun:test";
import directory from "../../../data/config/directory.json";
import live from "../../../fixtures/sharehub/live-nepse.json";
import { findContact } from "../src/features/assistant/_lib/find-contact";
import { findShare } from "../src/features/assistant/_lib/find-share";
import { spoken } from "../src/features/assistant/_lib/spoken";
import { topStories } from "../src/features/assistant/_lib/top-stories";
import type { DirectoryPack } from "../src/types/api/DirectoryPack";
import type { NewsItem } from "../src/types/api/NewsItem";
import type { StockQuote } from "../src/types/api/StockQuote";

const find = (name: string, website = false, said: string | null = null) => {
  const found = findContact(directory as DirectoryPack, { name, website, said });
  return {
    numbers: found.contacts.map((contact) => contact.number),
    sites: found.websites.map((site) => site.name),
    closest: found.closest,
  };
};

describe("a number or a site from the directory", () => {
  test("one number where one is meant", () => {
    for (const [name, number] of [
      ["Police", "100"],
      ["Nepal Police", "100"],
      ["Fire Brigade", "101"],
      ["Ambulance", "102"],
      ["Traffic Police", "103"],
      ["Women Helpline", "1145"],
    ] as const) {
      expect(find(name)).toEqual({ numbers: [number], sites: [], closest: false });
    }
  });

  test("something near is never passed off as what was asked", () => {
    expect(find("Norvic Hospital").closest).toBe(true);
    expect(find("hospital", false, "bir hospital").closest).toBe(true);
    expect(find("ambulance", false, "chito ambulance")).toEqual({
      numbers: ["102"],
      sites: [],
      closest: true,
    });
    for (const said of ["malai police", "nepal police"]) {
      expect(find("police", false, said)).toEqual({ numbers: ["100"], sites: [], closest: false });
    }
    expect(find("police", false, "traffic police").numbers[0]).toBe("103");
    expect(find("Suicide helpline")).toEqual({ numbers: ["1166"], sites: [], closest: true });
  });

  test("a name is the same said in English or in Nepali, in either script", () => {
    for (const [number, ...names] of [
      ["100", "नेपाल पुलिस", "पुलिस", "nepal prahari", "prahari", "प्रहरी", "नेपाल प्रहरी"],
      ["101", "फायर ब्रिगेड", "damkal", "दमकल"],
      ["102", "एम्बुलेन्स", "ambulance"],
      ["103", "ट्राफिक पुलिस", "traffic prahari", "ट्राफिक प्रहरी"],
      ["104", "मिसिङ चिल्ड्रेन", "haraeka balbalika"],
      ["1098", "चाइल्ड हेल्पलाइन", "bal helpline"],
      ["1145", "वुमन हेल्पलाइन", "mahila helpline"],
      ["1144", "टुरिस्ट पुलिस", "paryatak prahari"],
      ["1166", "मेन्टल हेल्थ", "mansik swasthya"],
      ["1150", "नेपाल इलेक्ट्रिसिटी अथोरिटी", "nepal bidyut pradhikaran"],
      ["1111", "हेलो सरकार", "hello sarkar"],
      ["1115", "हेल्थ मिनिस्ट्री", "swasthya mantralaya"],
      ["1234", "डिजास्टर हेल्पलाइन", "bipad helpline"],
    ] as const) {
      for (const name of names) {
        expect({ name, ...find(name) }).toEqual({
          name,
          numbers: [number],
          sites: [],
          closest: false,
        });
      }
    }
  });

  test("a name that isn't here is never given a number as if it were", () => {
    for (const name of [
      ...["वीर अस्पताल", "नर्भिक हस्पिटल", "टिचिङ हस्पिटल", "grande hospital", "आँखा अस्पताल"],
      ...["नेपाल आर्मी", "army", "सशस्त्र", "पुलिस एकेडेमी", "police academy", "साइबर ब्युरो"],
      ...["नबिल बैंक", "एभरेष्ट बैंक", "दराज", "पठाओ", "बुद्ध एयर", "नेपाल एयरलाइन्स"],
      ...["पलेस होटल", "पिज्जा हट", "स्कुल बस", "रेडक्रस", "red cross", "ब्लड बैंक"],
    ]) {
      const { numbers, closest } = find(name);
      expect({ name, sure: numbers.length > 0 && !closest }).toEqual({ name, sure: false });
    }
  });

  test("a number for something else than its name says what it is for", () => {
    const of = (name: string) =>
      findContact(directory as DirectoryPack, { name, website: false, said: null }).handles?.title;
    expect(find("hospital").numbers).toEqual(["1115"]);
    expect(of("hospital")).toBe("Free hospital treatment");
    expect(of("Police")).toBeUndefined();
  });

  test("a site where there is no number, and nothing where there is neither", () => {
    expect(find("Passport application").sites).toEqual(["Passport application"]);
    expect(find("Nepal Electricity Authority", true).sites).toHaveLength(1);
    expect(find("Tribhuvan University")).toEqual({ numbers: [], sites: [], closest: false });
  });
});

test("a share by its symbol or its name, as written or as said", () => {
  const quotes = live.data.map(
    ({ symbol, securityName }) => ({ symbol, companyName: securityName }) as StockQuote,
  );
  for (const [asked, symbol] of [
    ["nabil", "NABIL"],
    ["नबिल", "NABIL"],
    ["नबिल बैंक", "NABIL"],
    ["हिमालयन बैंक", "HBL"],
    ["चिलिमे", "CHCL"],
    // Many go by these, and none by the last.
    ["बैंक", undefined],
    ["नेपाल", undefined],
    ["टेस्ला", undefined],
  ]) {
    expect({ asked, symbol: findShare(quotes, asked ?? "")?.symbol }).toEqual({ asked, symbol });
  }
});

describe("what is said of it", () => {
  test("a short number is said as people say it, a long one isn't", () => {
    expect(spoken.contact("नेपाल प्रहरी", "100", 1, false)).toBe("नेपाल प्रहरीको नम्बर 100 हो।");
    expect(spoken.contact("महिला हेल्पलाइन", "1145", 1, false)).toEndWith("एक एक चार पाँच हो।");
    expect(spoken.contact("नेपाल प्रहरी", "100", 1, true)).toBe(
      "सायद नेपाल प्रहरी खोज्नुभएको हो। त्यसको नम्बर 100 हो।",
    );
    expect(spoken.contact("गृह मन्त्रालय", "01-4211208", 1, false)).toEndWith("स्क्रिनमा छ।");
  });

  test("sums", () => {
    expect(spoken.conversion(5, "रोपनी", 80, "आना")).toBe("5 रोपनी भनेको 80 आना हो।");
    expect(spoken.conversion(1, "आना", 0.0625, "रोपनी")).toBe("1 आना भनेको 0.063 रोपनी हो।");
    expect(spoken.vat(true, 1130, 130)).toBe(
      "भ्याट जोड्दा 1 हजार 130 रुपैयाँ हुन्छ। भ्याट मात्र 130 रुपैयाँ हो।",
    );
    expect(spoken.interest(24000, 124000)).toBe(
      "ब्याज 24 हजार रुपैयाँ हुन्छ। साँवासहित जम्मा 1 लाख 24 हजार रुपैयाँ।",
    );
  });
});

test("the news is from several newsrooms, what can be read out first", () => {
  const story = (source: string, title: string) => ({ source, sourceKey: null, title }) as NewsItem;
  const shown = topStories(
    [
      story("kathmanduPost", "One"),
      story("ratopati", "एक"),
      story("ratopati", "दुई"),
      story("kantipur", "तीन"),
    ],
    3,
  );
  expect(shown.map((each) => each.title)).toEqual(["एक", "तीन", "दुई"]);
  expect(spoken.news(["एक।", "दुई", "तीन", "चार"], 4)).toBe(
    "एक। अर्को समाचार, दुई। अर्को समाचार, तीन।",
  );
});

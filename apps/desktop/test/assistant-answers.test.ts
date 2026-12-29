import { describe, expect, test } from "bun:test";
import directory from "../../../data/config/directory.json";
import { findContact } from "../src/features/assistant/_lib/find-contact";
import { spoken } from "../src/features/assistant/_lib/spoken";
import { topStories } from "../src/features/assistant/_lib/top-stories";
import type { DirectoryPack } from "../src/types/api/DirectoryPack";
import type { NewsItem } from "../src/types/api/NewsItem";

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

describe("what is said of it", () => {
  test("a short number is dialled digit by digit, a long one isn't said", () => {
    expect(spoken.contact("नेपाल प्रहरी", "100", 1, false)).toBe("नेपाल प्रहरीको नम्बर एक शून्य शून्य।");
    expect(spoken.contact("गृह मन्त्रालय", "01-4211208", 1, false)).toEndWith("स्क्रिनमा छ।");
  });

  test("sums", () => {
    expect(spoken.conversion(5, "रोपनी", 80, "आना")).toBe("5 रोपनी भनेको 80 आना।");
    expect(spoken.conversion(1, "आना", 0.0625, "रोपनी")).toBe("1 आना भनेको 0.063 रोपनी।");
    expect(spoken.vat(true, 1130, 130)).toBe("भ्याट जोडेर 1 हजार 130 रुपैयाँ। भ्याट 130 रुपैयाँ।");
    expect(spoken.interest(24000, 124000)).toBe("ब्याज 24 हजार रुपैयाँ। साँवासहित 1 लाख 24 हजार रुपैयाँ।");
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
  expect(spoken.news(["एक।", "दुई", "तीन", "चार"], 4)).toBe("एक। दुई। तीन।");
});

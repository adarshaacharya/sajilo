import { describe, expect, test } from "bun:test";
import directory from "../../../data/config/directory.json";
import offices from "../../../data/config/offices.json";
import places from "../../../data/places/nepal.json";
import { type DirectorySources, searchDirectory } from "../src/shared/lib/directory-search";
import type { DirectoryPack } from "../src/types/api/DirectoryPack";
import type { Office } from "../src/types/api/Office";

const SOURCES: DirectorySources = {
  directory: directory as DirectoryPack,
  offices: offices.offices as Office[],
  places,
  district: "Kaski",
};

const ask = (query: string) => searchDirectory(query, SOURCES);
const firstNeed = (query: string) => ask(query).needs[0];

describe("a question finds what it is about", () => {
  const questions: Record<string, string[]> = {
    passport: [
      "how do I get a passport",
      "passport kasari banaune",
      "पासपोर्ट कसरी बनाउने?",
      "pasport",
    ],
    "driving-licence": [
      "how to renew my driving license",
      "licence renew garna kaha jane",
      "लाइसेन्स नवीकरण",
    ],
    citizenship: [
      "nagarikta kasari banaune",
      "नागरिकता बनाउन के चाहिन्छ",
      "change name in citizenship",
    ],
    electricity: [
      "where to pay electricity bill",
      "bijuli gayo kaslai call garne",
      "बिजुलीको बिल कसरी तिर्ने",
      "NEA",
    ],
    police: ["my phone was stolen", "police"],
    "police-report": ["police report", "प्रहरी रिपोर्ट"],
    "foreign-job": ["labour permit for qatar"],
    korea: ["i want to work in korea"],
    "foreign-job-fraud": ["manpower le thagyo"],
    corruption: ["report a bribe"],
    "civil-registration": ["janma darta kaha garne", "जन्मदर्ता"],
    water: ["water bill kathmandu"],
    tax: ["pan card kasari banaune", "vat"],
  };
  for (const [need, queries] of Object.entries(questions)) {
    for (const query of queries) {
      test(`${query} -> ${need}`, () => {
        expect(firstNeed(query)?.need.id).toBe(need);
        expect(ask(query).closest).toBe(false);
      });
    }
  }
});

describe("an office everyone has their own of", () => {
  const offered = (query: string) => firstNeed(query)?.offices.map((office) => office.name);

  test("is the one in the place named", () => {
    expect(offered("where is the ward office in Pokhara")).toEqual(["Pokhara Metropolitan City"]);
    expect(offered("पोखराको वडा कार्यालय")).toEqual(["Pokhara Metropolitan City"]);
    expect(offered("citizenship in jhapa")).toEqual(["District Administration Office, Jhapa"]);
  });

  test("is the reader's own when no place is named", () => {
    expect(offered("nagarikta")).toEqual(["District Administration Office, Kaski"]);
    expect(offered("वडा")?.[0]).toBe("Pokhara Metropolitan City");
  });
});

describe("a name finds its office", () => {
  const names: Record<string, string> = {
    NRB: "Nepal Rastra Bank",
    bheemdatta: "Bheemdatta Municipality",
    पोखरा: "Pokhara Metropolitan City",
    kaski: "District Administration Office, Kaski",
    "artha mantralaya": "Ministry of Finance",
    "nepali embassy in japan": "Embassy of Nepal, Japan",
  };
  for (const [query, name] of Object.entries(names)) {
    test(query, () => expect(ask(query).offices[0]?.name).toBe(name));
  }

  test("and a number finds its line, with or without the dash", () => {
    expect(ask("4211208").contacts).toHaveLength(1);
    expect(ask("०१-४२११२०८").contacts).toHaveLength(1);
  });
});

test("a part match says so, and nonsense finds nothing", () => {
  expect(ask("noc for australia").closest).toBe(true);
  const nothing = ask("zzzz");
  expect(nothing.needs.length + nothing.offices.length + nothing.websites.length).toBe(0);
  expect(nothing.closest).toBe(false);
});

test("nothing is listed twice", () => {
  const { needs, offices, websites } = ask("police");
  const shown = needs.flatMap((need) => [...need.offices, ...need.websites]);
  for (const item of [...offices, ...websites]) expect(shown).not.toContain(item);
});

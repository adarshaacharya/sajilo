import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { isPrivate } from "../src/private";

function rows(name: string): [string, string][] {
  const text = readFileSync(new URL(`../../../fixtures/assistant/${name}`, import.meta.url), "utf8");
  return text
    .split("\n")
    .filter((line) => line !== "" && !line.startsWith("#"))
    .map((line) => {
      const [question = "", answer = ""] = line.split("\t");
      return [question, answer];
    });
}

const HARMLESS = ["get_weather"];

describe("isPrivate", () => {
  test("throws away what isn't one of the open actions", () => {
    expect(isPrivate("aaja ko mausam", ["get_weather"])).toBeFalse();
    expect(isPrivate("aaja ko mausam", ["add_note"])).toBeTrue();
    expect(isPrivate("aaja ko mausam", ["get_weather", "my_shares"])).toBeTrue();
    expect(isPrivate("aaja ko mausam", ["read_diary"])).toBeTrue();
  });

  test("throws away numbers, addresses, names and private words", () => {
    for (const question of [
      "9841000000 kasko ho",
      "९८४१-०००-००० कसको हो",
      "nine eight four one",
      "नौ आठ चार एक",
      "9 8 four ek",
      "a.b@example.com lai",
      "example.com kholau",
      "https://example.com/a",
      "sitalai kati bajyo",
      "सीताको राशिफल",
      "mero password k ho",
      "ghar jana kati time",
      "अस्पतालमा कति बज्यो",
    ]) {
      expect([question, isPrivate(question, HARMLESS)]).toEqual([question, true]);
    }
  });

  test("throws away what isn't one line of Nepali or English", () => {
    for (const question of ["", "  ", "?!", "a\nb", "今天天气", "\u0000", "aaja ".repeat(40)]) {
      expect(isPrivate(question, HARMLESS)).toBeTrue();
    }
  });

  test("keeps one gap, and none when nothing was understood", () => {
    expect(isPrivate("[?] ko mausam", HARMLESS)).toBeFalse();
    expect(isPrivate("[?] [?] ko mausam", HARMLESS)).toBeTrue();
    expect(isPrivate("[?] ko mausam", [])).toBeTrue();
    expect(isPrivate("malai nidra lagyo", [])).toBeTrue();
    expect(isPrivate("aaja k khane", [])).toBeFalse();
  });

  test("keeps ordinary questions", () => {
    for (const question of [
      "aaja ko mausam kasto cha?",
      "आज कति गते हो",
      "2083 ko dashain",
      "1.5 tola sun",
      "aaja ko mausam. bholi ko pani",
      "९ बजे कतारमा कति बज्छ…",
    ]) {
      expect([question, isPrivate(question, HARMLESS)]).toEqual([question, false]);
    }
  });

  // The app holds these back; this is what happens if one doesn't.
  test("stops nearly every private question on the lists by itself", () => {
    const through = (name: string) => rows(name).filter(([question]) => !isPrivate(question, HARMLESS));
    expect(through("private.tsv")).toEqual([]);
    expect(through("private-new.tsv").length).toBeLessThanOrEqual(4);
    const numbers = [...rows("numbers.tsv"), ...rows("numbers-new.tsv")].filter(([, answer]) => answer.startsWith("keep"));
    expect(numbers.length).toBeGreaterThan(30);
    expect(numbers.filter(([question]) => !isPrivate(question, HARMLESS))).toEqual([]);
  });

  test("keeps most everyday questions", () => {
    const kept = rows("everyday.tsv").filter(([question, to]) => !isPrivate(question, to.startsWith("nothing") ? [] : HARMLESS));
    expect(kept.length).toBeGreaterThanOrEqual(78);
  });
});

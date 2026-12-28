import { describe, expect, test } from "bun:test";
import { computerSpecs, utcMonth } from "../src/computer";

const laptop = {
  system: "Windows 11 24H2",
  model: "Dell Inspiron 15 3511",
  processor: "11th Gen Intel(R) Core(TM) i5-1135G7 @ 2.40GHz",
  cores: 4,
  graphics: "Intel(R) Iris(R) Xe Graphics + NVIDIA GeForce MX350",
  ramGb: 8,
  freeDisk: "20-50",
};

describe("computerSpecs", () => {
  test("keeps ordinary specs as sent", () => {
    expect(computerSpecs(laptop)).toEqual(laptop);
    expect(computerSpecs({ system: "macOS 26.2", model: "MacBookPro18,3" })?.model).toBe("MacBookPro18,3");
  });

  test("drops a bad value and keeps the rest", () => {
    const specs = computerSpecs({
      ...laptop,
      model: "x".repeat(65),
      processor: "<script>",
      cores: 0,
      ramGb: 7.5,
      freeDisk: "37",
    });
    expect(specs).toEqual({ ...laptop, model: "", processor: "", cores: 0, ramGb: 0, freeDisk: "" });
    expect(computerSpecs({ ...laptop, cores: 513, ramGb: "8" })).toEqual({ ...laptop, cores: 0, ramGb: 0 });
  });

  test("drops anything shaped like one computer's identifier", () => {
    for (const model of [
      "407488fe-960a-43b5-a265-8fd0e9200b8f",
      "PC 00-1A-2B-3C-4D-5E",
      "00:1A:2B:3C:4D:5E",
      "192.168.1.20",
    ]) {
      expect(computerSpecs({ ...laptop, model })?.model).toBe("");
    }
  });

  test("ignores fields it does not know, and a message with nothing usable", () => {
    expect(computerSpecs({ ...laptop, serial: "W1KS427111E", installId: "x" })).toEqual(laptop);
    expect(computerSpecs({})).toBeNull();
    expect(computerSpecs({ model: 3 })).toBeNull();
  });
});

test("keeps only the month", () => {
  expect(utcMonth(Date.UTC(2026, 11, 28, 15, 4, 5))).toBe("2026-12");
});

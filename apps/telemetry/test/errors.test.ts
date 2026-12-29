import { describe, expect, test } from "bun:test";
import { errorReport } from "../src/errors";

const link = {
  version: "0.1.52",
  system: "Ubuntu 24.04",
  package: "appimage",
  place: "link",
  message: "/usr/bin/xdg-open ended with exit status: 127: symbol lookup error",
  trace: "",
};

describe("errorReport", () => {
  test("keeps what the app sends", () => {
    expect(errorReport(link)).toEqual(link);
    const trace = "Error: x\nrender@tauri://localhost/assets/index-Bx1.js:12:345";
    expect(errorReport({ ...link, place: "screen", trace })?.trace).toBe(trace);
  });

  test("keeps a freeze and a source that changed", () => {
    expect(errorReport({ ...link, place: "freeze" })).toEqual({ ...link, place: "freeze" });
    expect(errorReport({ ...link, place: "source" })).toEqual({ ...link, place: "source", system: "" });
  });

  test("drops what it does not know", () => {
    expect(errorReport({ ...link, installId: "x", country: "NP" })).toEqual(link);
  });

  test("refuses anything else", () => {
    for (const bad of [
      { version: "1" },
      { system: 3 },
      { package: "snap" },
      { place: "keylogger" },
      { message: "" },
      { message: "x".repeat(501) },
      { trace: "x".repeat(3_001) },
      { trace: undefined },
      { message: "नागरिकता" },
      { message: "no file /home/sita/a.db" },
      { message: "no file C:\\Users\\sita" },
      { message: "to sita@example.com" },
    ]) {
      expect(errorReport({ ...link, ...bad })).toBeNull();
    }
  });
});

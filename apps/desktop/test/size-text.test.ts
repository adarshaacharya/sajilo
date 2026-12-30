import { expect, test } from "bun:test";
import { sizeText } from "../src/features/assistant/_lib/size-text";

test("a size is rounded, and what has to be freed is rounded up", () => {
  expect(sizeText(620, "latin")).toBe("620 MB");
  expect(sizeText(2305, "latin")).toBe("2.3 GB");
  expect(sizeText(1853, "devanagari")).toBe("१.९ GB");
  expect(sizeText(2305, "latin", Math.ceil)).toBe("2.4 GB");
});

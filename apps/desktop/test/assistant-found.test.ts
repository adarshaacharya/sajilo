import { expect, test } from "bun:test";
import { DONE, foundDay, foundTime, nothing, written } from "../src/features/assistant/_lib/found";

test("a result is written as the assistant's model was shown them", () => {
  expect(written({ index: 2745.31, change: "+0.4%", open: false })).toBe(
    '{"index": 2745.31, "change": "+0.4%", "open": false}',
  );
  expect(written({ plans: [{ title: "Dentist" }, { title: "दूध, रोटी" }] })).toBe(
    '{"plans": [{"title": "Dentist"}, {"title": "दूध, रोटी"}]}',
  );
  expect(written(DONE)).toBe('{"ok": true}');
  expect(written(nothing("not reached"))).toBe('{"error": "not reached"}');
});

test("what isn't known is left out", () => {
  expect(written({ due: null, amount: undefined, paid: 0 })).toBe('{"paid": 0}');
});

test("days and times read as the ones the model names itself", () => {
  expect(foundDay({ year: 2083, month: 9, day: 5 })).toBe("BS 2083-09-05");
  expect(foundTime({ hour: 7, minute: 5 })).toBe("07:05");
});

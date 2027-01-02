/**
 * Records what Sajilo says on the site's page about the assistant, with the
 * voice the app itself uses; `src/ask/voice.ts` puts the pieces together.
 *
 *   PIPER=/path/to/piper VOICE=/path/to/ne_NP-google-medium.onnx bun run voice
 *   bun run voice --check      only tells what is missing
 *
 * The page hears three questions: the date, the time in Qatar, and the date
 * with the weather. Their answers are worded here by the app's own `spoken`,
 * for every day of `days.json` and every minute. Needs ffmpeg. What is already
 * recorded is kept: to record all of it anew, empty the folder first.
 */
import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { spoken } from "../../desktop/src/features/assistant/_lib/spoken";
import days from "../src/ask/data/days.json";
import { fileOf, piecesOf, VOICE_RATE } from "../src/ask/voice";
import scenes from "../src/data/scenes.json";

const OUT = join(import.meta.dir, "../../landing/public/assets/voices/sajilo");

const lines: string[] = [];
for (const { conversion, event } of days.days) {
  const holiday = event ? event.is_public_holiday : null;
  const off = Boolean(holiday || conversion.weeklyHoliday);
  lines.push(
    spoken.day(
      {
        away: 0,
        weekday: conversion.weekday,
        month: conversion.nepaliMonthName,
        day: conversion.nepali.day,
        year: conversion.nepali.year,
      },
      // As `DayAnswer` says it.
      holiday && event?.name ? event.name : off || (holiday === null ? null : false),
    ),
  );
}
for (let hour = 0; hour < 24; hour++) {
  for (let minute = 0; minute < 60; minute++) lines.push(spoken.time({ hour, minute }, "त्यहाँ"));
}
const weather = scenes.commands.get_weather.value;
const kathmandu = scenes.commands.list_places.find(({ id }) => id === "kathmandu");
if (!kathmandu) throw new Error("Kathmandu is not in the recording");
for (const high of [null, weather.highCelsius]) {
  const sky = weather.condition as Parameters<typeof spoken.weatherNow>[1]["sky"];
  lines.push(
    spoken.weatherNow(kathmandu.nameNe, { degrees: weather.temperatureCelsius, high, sky }, false),
  );
}

const pieces = [...new Set(lines.flatMap(piecesOf))];
const names = new Set(pieces.map(fileOf));
if (names.size !== pieces.length) throw new Error("Two pieces share a name");
mkdirSync(OUT, { recursive: true });
const missing = pieces.filter((piece) => !existsSync(join(OUT, fileOf(piece))));
console.log(`${pieces.length} pieces, ${missing.length} not recorded`);
if (process.argv.includes("--check")) process.exit(missing.length > 0 ? 1 : 0);

const { PIPER, VOICE } = process.env;
if (!PIPER || !VOICE) throw new Error("Set PIPER and VOICE; see the top of this file");

/** As the app gives it to the voice: see `as_read` in `voice.rs`. A piece that
 * isn't the end of its sentence mustn't sound like one. */
const asRead = (piece: string) =>
  piece.replace(/\d/g, (digit) => "०१२३४५६७८९"[Number(digit)] ?? digit).replace(/बजेर$/, "बजेर,");

const run = (command: string, args: string[]) => {
  const { status, stderr } = spawnSync(command, args, { encoding: "utf8" });
  if (status !== 0) throw new Error(`${command}: ${stderr}`);
};

if (missing.length > 0) {
  const work = mkdtempSync(join(tmpdir(), "sajilo-voice-"));
  const list = join(work, "lines.txt");
  writeFileSync(list, `${missing.map(asRead).join("\n")}\n`);
  run(PIPER, ["-m", VOICE, "-i", list, "-d", work]);
  // Named by the time each was made, so in the order of the list.
  const made = readdirSync(work)
    .filter((name) => name.endsWith(".wav"))
    .sort((a, b) => (BigInt(a.replace(/\D/g, "")) < BigInt(b.replace(/\D/g, "")) ? -1 : 1));
  if (made.length !== missing.length) throw new Error(`${made.length} of ${missing.length} made`);
  // The quiet at both ends is cut: how long to pause is the page's to say.
  const trim = "silenceremove=start_periods=1:start_threshold=-46dB:start_silence=0.02";
  missing.forEach((piece, at) => {
    run("ffmpeg", [
      ...["-v", "error", "-y", "-i", join(work, made[at] ?? "")],
      ...["-af", `${trim},areverse,${trim},areverse`],
      ...["-ar", String(VOICE_RATE), "-ac", "1", "-b:a", "32k", join(OUT, fileOf(piece))],
    ]);
  });
  rmSync(work, { recursive: true });
}
for (const name of readdirSync(OUT)) if (!names.has(name)) console.log(`No longer said: ${name}`);

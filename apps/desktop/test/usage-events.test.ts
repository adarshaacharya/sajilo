import { expect, test } from "bun:test";
import { Glob } from "bun";

/** The shell silently drops a name it doesn't list, so a feature counted here
 * but not there would look like one nobody uses. */
test("every feature the UI counts is on the shell's list", async () => {
  const shell = await Bun.file(`${import.meta.dir}/../src-tauri/src/commands/telemetry.rs`).text();
  const listed = [...shell.matchAll(/^ {4}"([a-z0-9.-]+)",$/gm)].map((match) => match[1] ?? "");
  const src = `${import.meta.dir}/../src`;
  const missing: string[] = [];
  let counted = 0;
  for await (const file of new Glob("**/*.{ts,tsx}").scan(src)) {
    const source = await Bun.file(`${src}/${file}`).text();
    // A whole name, or a template's fixed start: `tab.bazar.${tab}`.
    for (const [, name, start] of source.matchAll(/\btrack\((?:"([^"]+)"|`([^`$]+)\$\{)/g)) {
      counted += 1;
      const known = name
        ? listed.includes(name)
        : listed.some((each) => each.startsWith(start ?? ""));
      if (!known) missing.push(name ?? `${start}…`);
    }
  }
  expect(counted).toBeGreaterThan(20);
  expect(missing).toEqual([]);
});

/**
 * Writes `src-tauri/libraries.txt`: the libraries built into Sajilo and its
 * listening program, each with its licence and the notice it asks to be
 * copied along. Part of making an installer; see `tauri.engine.conf.json`.
 *
 * It reads what is really there, the crates and packages on this computer, so
 * nothing has to be kept up to date by hand.
 */
import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

interface Library {
  name: string;
  version: string;
  license: string;
  source: string;
  folder: string;
}

interface Crate {
  id: string;
  name: string;
  version: string;
  license: string | null;
  license_file: string | null;
  repository: string | null;
  manifest_path: string;
  source: string | null;
}

interface CrateGraph {
  packages: Crate[];
  resolve: {
    nodes: { id: string; deps: { pkg: string; dep_kinds: { kind: string | null }[] }[] }[];
  };
}

const app = join(import.meta.dir, "..");
const root = join(app, "../..");
const out = join(app, "src-tauri/libraries.txt");
const NOTICE = /^(licen[cs]e|copying|copyright|notice|unlicense)/i;

/** The crates that `start` needs to run, not those that only build or test it. */
function crates(manifest: string, start: string): Library[] {
  // Tauri says which system the installer is for.
  const target = process.env.TAURI_ENV_TARGET_TRIPLE;
  const only = target ? ["--filter-platform", target] : [];
  const args = ["metadata", "--format-version", "1", "--locked", "--manifest-path", manifest];
  const { stdout, stderr, status } = spawnSync("cargo", [...args, ...only], {
    encoding: "utf8",
    maxBuffer: 1 << 28,
  });
  if (status !== 0) throw new Error(`cargo metadata: ${stderr}`);
  const { packages, resolve } = JSON.parse(stdout) as CrateGraph;
  const crate = new Map(packages.map((each) => [each.id, each]));
  const needs = new Map(resolve.nodes.map((node) => [node.id, node.deps]));
  const first = packages.find((each) => each.name === start && !each.source);
  if (!first) throw new Error(`${start} isn't in ${manifest}`);
  const found = new Set([first.id]);
  for (const id of found) {
    for (const dep of needs.get(id) ?? []) {
      if (dep.dep_kinds.some(({ kind }) => kind === null)) found.add(dep.pkg);
    }
  }
  return [...found].flatMap((id) => {
    const each = crate.get(id);
    // Without a source it is Sajilo's own.
    if (!each?.source) return [];
    return {
      name: each.name,
      version: each.version,
      license: each.license ?? each.license_file ?? "",
      source: each.repository ?? `https://crates.io/crates/${each.name}`,
      folder: dirname(each.manifest_path),
    };
  });
}

/** Where `name` is, as asked for from `folder`. */
function packageFolder(name: string, folder: string): string | null {
  for (let at = folder; at.startsWith(app); at = dirname(at)) {
    const found = join(at, "node_modules", name);
    if (existsSync(join(found, "package.json"))) return found;
  }
  return null;
}

/** What ends up on the pages. Tailwind only builds them, but its base styles
 * are in what it builds. */
function packages(): Library[] {
  const read = (folder: string) => JSON.parse(readFileSync(join(folder, "package.json"), "utf8"));
  const found = new Map<string, Library>();
  const add = (name: string, from: string, optional: boolean) => {
    const folder = packageFolder(name, from);
    if (!folder && optional) return;
    if (!folder) throw new Error(`${name} isn't installed`);
    if (found.has(folder)) return;
    const { version, license, repository, dependencies, peerDependencies } = read(folder);
    const source = typeof repository === "string" ? repository : repository?.url;
    found.set(folder, {
      name,
      version,
      license: license ?? "",
      source: source ?? `https://www.npmjs.com/package/${name}`,
      folder,
    });
    for (const next of Object.keys(dependencies ?? {})) add(next, folder, false);
    for (const next of Object.keys(peerDependencies ?? {})) add(next, folder, true);
  };
  for (const name of [...Object.keys(read(app).dependencies), "tailwindcss"]) {
    add(name, app, false);
  }
  return [...found.values()];
}

function notices({ folder }: Library): string[] {
  return readdirSync(folder)
    .filter((file) => NOTICE.test(file) && statSync(join(folder, file)).isFile())
    .sort()
    .map((file) => readFileSync(join(folder, file), "utf8").replaceAll("\r\n", "\n").trim())
    .filter((text) => text !== "");
}

const libraries = [
  ...crates(join(root, "Cargo.toml"), "sajilo-desktop"),
  ...crates(join(root, "engine/listener/Cargo.toml"), "sajilo-listener"),
  ...packages(),
];
const unknown = libraries.filter((each) => !each.license && notices(each).length === 0);
if (unknown.length > 0) {
  const names = unknown.map(({ name, version }) => `${name} ${version}`);
  throw new Error(`These say nothing about their licence: ${names.join(", ")}`);
}

const title = ({ name, version, license }: Library) => `${name} ${version} (${license})`;
const byName = (one: string, other: string) => one.localeCompare(other, "en");
/** Most share the words of a few licences, so each text stands here once. */
const texts = new Map<string, Set<string>>();
const lines = new Set<string>();
const bare = new Set<string>();
for (const library of libraries) {
  const own = notices(library);
  lines.add(`${title(library)}\n  ${library.source}`);
  if (own.length === 0) bare.add(title(library));
  for (const text of own) {
    texts.set(text, (texts.get(text) ?? new Set()).add(title(library)));
  }
}
const sorted = (all: Set<string>) => [...all].sort(byName);
const RULE = "=".repeat(72);
writeFileSync(
  out,
  [
    "Sajilo is built with the libraries below. Each belongs to its authors and is\nused under its own licence. The source of each is at its address.",
    ...sorted(lines),
    `${RULE}\nThese came with no text of their own. The licence each one names is among\nthose further down, or at its address.\n\n${sorted(bare).join("\n")}`,
    ...[...texts]
      .map(([text, all]) => `${RULE}\n${sorted(all).join("\n")}\n${RULE}\n\n${text}`)
      .sort(byName),
  ].join("\n\n"),
);
console.log(`${lines.size} libraries, ${texts.size} texts, ${bare.size} without one: ${out}`);

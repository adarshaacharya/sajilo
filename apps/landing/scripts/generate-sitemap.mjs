#!/usr/bin/env bun
/**
 * Writes dist/sitemap.xml from whatever `astro build` actually produced, so
 * it can never drift the way the old hand-written public/sitemap.xml did —
 * that one still listed three pages after the site had grown to a dozen,
 * missing /report.html, /license.html, /releases.html and every release's
 * own page entirely.
 *
 * Runs as the last step of `bun run build`, after Astro has written dist/.
 */

import { readdir, readFile, writeFile, stat } from "node:fs/promises";
import { execFileSync } from "node:child_process";

const SITE = "https://sajilo.fyi";
const DIST = new URL("../dist/", import.meta.url);

// Never indexed: the 404 page, the OG-image render target (a dev tool, not a
// page), the embedded showcase app (an iframe target with no page of its
// own, copied under assets/), and paginated release-list pages past the
// first — those already carry their own <meta name="robots" content="noindex">,
// listing them here too would just contradict that tag.
// `install.html` and `guide.html` only redirect into the docs now.
const EXCLUDE = [
  /^404\.html$/,
  /^og\.html$/,
  /^assets\//,
  /^releases\/page\//,
  /^install\.html$/,
  /^guide\.html$/,
];

const releases = JSON.parse(await readFile(new URL("../src/data/releases.json", import.meta.url), "utf8"));
const releaseDate = new Map(releases.map((r) => [r.version, r.publishedAt.slice(0, 10)]));
// Beta release pages carry noindex (see releases/[version].astro); listing
// them here would contradict that tag.
const isBeta = (v) => v.includes("-") || releases.find((r) => r.version === v)?.prerelease;

/** The day a source file last changed in git, so `lastmod` moves only when a
 * page really does. Falls back to the build output's mtime where git has no
 * answer (a shallow clone, an untracked file). */
function gitDate(...paths) {
  try {
    const out = execFileSync("git", ["log", "-1", "--format=%cs", "--", ...paths], {
      cwd: new URL("..", import.meta.url),
      encoding: "utf8",
    }).trim();
    return out || null;
  } catch {
    return null;
  }
}

/** When the page at `pathname` last changed in substance. */
function lastmodFor(pathname) {
  const latestRelease = releases[0]?.publishedAt.slice(0, 10);
  if (pathname === "/") return [gitDate("src/pages/index.astro", "src/components/home", "src/layouts"), latestRelease].filter(Boolean).sort().at(-1);
  if (pathname === "/releases" || pathname === "/download") return latestRelease;
  const release = pathname.match(/^\/releases\/([^/]+)$/);
  if (release) return releaseDate.get(release[1]) ?? null;
  // The calendar pages change when the recorded calendar or their templates do.
  if (pathname === "/calendar" || pathname.startsWith("/calendar/")) {
    return gitDate("../showcase/src/data/calendar.json", "src/pages/calendar", "src/pages/calendar.astro", "src/lib/bs-calendar.ts");
  }
  const doc = pathname.match(/^\/docs\/([^/]+)$/);
  if (doc) return gitDate(`src/content/docs/${doc[1]}.md`, "src/layouts/Docs.astro");
  return gitDate(`src/pages${pathname}.astro`);
}

/** Weekly for pages whose content keeps changing; a release's own page is
 * effectively frozen the moment it's published. */
function priorityAndFreq(pathname) {
  if (pathname === "/") return { priority: "1.0", changefreq: "weekly" };
  if (pathname === "/calendar") return { priority: "0.9", changefreq: "monthly" };
  if (/^\/calendar\/\d+$/.test(pathname)) return { priority: "0.8", changefreq: "monthly" };
  if (pathname.startsWith("/calendar/")) return { priority: "0.7", changefreq: "monthly" };
  if (pathname === "/releases") return { priority: "0.8", changefreq: "weekly" };
  if (pathname.startsWith("/releases/")) return { priority: "0.3", changefreq: "never" };
  if (pathname === "/docs") return { priority: "0.7", changefreq: "monthly" };
  if (pathname.startsWith("/docs/")) return { priority: "0.6", changefreq: "monthly" };
  if (pathname === "/report") return { priority: "0.5", changefreq: "monthly" };
  return { priority: "0.4", changefreq: "yearly" };
}

async function htmlFiles(dir) {
  const entries = await readdir(new URL(dir, DIST), { withFileTypes: true });
  const files = [];
  for (const entry of entries) {
    const rel = dir === "" ? entry.name : `${dir}/${entry.name}`;
    if (entry.isDirectory()) {
      files.push(...(await htmlFiles(rel)));
    } else if (entry.name.endsWith(".html")) {
      files.push(rel);
    }
  }
  return files;
}

const files = (await htmlFiles(""))
  .filter((f) => !EXCLUDE.some((re) => re.test(f)))
  .filter((f) => !(f.startsWith("releases/") && isBeta(f.slice("releases/".length, -".html".length))));

const urls = await Promise.all(
  files.map(async (file) => {
    // Cloudflare serves each page without its extension and redirects the
    // `.html` form there, so the sitemap lists the URL that answers 200 —
    // the same one each page's canonical tag names.
    const pathname = file === "index.html" ? "/" : `/${file.slice(0, -".html".length)}`;
    const { priority, changefreq } = priorityAndFreq(pathname);
    const lastmod = lastmodFor(pathname) ?? (await stat(new URL(file, DIST))).mtime.toISOString().slice(0, 10);
    return { loc: `${SITE}${pathname}`, lastmod, priority, changefreq };
  }),
);

// Deterministic order: the file walk order depends on the filesystem, and a
// sitemap that reshuffles itself on every build is a needless diff.
urls.sort((a, b) => a.loc.localeCompare(b.loc));

const xml = [
  '<?xml version="1.0" encoding="UTF-8"?>',
  '<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">',
  ...urls.map(
    (u) =>
      `  <url>\n    <loc>${u.loc}</loc>\n    <lastmod>${u.lastmod}</lastmod>\n    <changefreq>${u.changefreq}</changefreq>\n    <priority>${u.priority}</priority>\n  </url>`,
  ),
  "</urlset>",
  "",
].join("\n");

await writeFile(new URL("sitemap.xml", DIST), xml);
console.log(`Wrote sitemap.xml with ${urls.length} URLs`);

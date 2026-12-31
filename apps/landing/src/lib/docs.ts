import type { MarkdownHeading } from "astro";
import { type CollectionEntry, getCollection } from "astro:content";
import { ASSISTANT_IS_OUT } from "../data/release";

export type Doc = CollectionEntry<"docs">;

/** The sidebar groups, in order. */
export const SECTIONS = [
  { id: "start", label: "Getting started" },
  { id: "features", label: "Using Sajilo" },
  { id: "help", label: "Help" },
] as const;

/** The same guide for each system, in the order the switch shows them. */
export const INSTALL_GUIDES = [
  { id: "install-windows", label: "Windows" },
  { id: "install-macos", label: "macOS" },
  { id: "install-linux", label: "Linux" },
] as const;

/** Every page, in reading order: by section, then by `order`. */
export async function orderedDocs(): Promise<Doc[]> {
  const docs = await getCollection("docs");
  const rank = (doc: Doc) => SECTIONS.findIndex((section) => section.id === doc.data.section);
  return docs.sort((a, b) => rank(a) - rank(b) || a.data.order - b.data.order);
}

export function docHref(doc: Doc): string {
  return `/docs/${doc.id}`;
}

/** The page as Markdown, at an address of its own. */
export function docMarkdownHref(doc: Doc): string {
  return `${docHref(doc)}.md`;
}

/** What the page says first while the released app doesn't have what it is
 * about: a few bold words, then the rest. */
export function docSoon(doc: Doc): { lead: string; text: string } | undefined {
  if (!doc.data.assistant || ASSISTANT_IS_OUT) return undefined;
  return {
    lead: "Coming soon.",
    text: "Sajilo Assistant comes with Sajilo 1.0. It isn’t in the app yet.",
  };
}

/** Where the page's source is edited. */
export function docEditUrl(doc: Doc): string {
  return `https://github.com/adarshaacharya/sajilo/edit/main/apps/landing/src/content/docs/${doc.id}.md`;
}

/** A new GitHub issue that already says which page it is about. */
export function docIssueUrl(doc: Doc): string {
  const query = new URLSearchParams({
    title: `Docs: ${doc.data.title}`,
    body: `Page: https://sajilo.fyi${docHref(doc)}\n\n`,
    labels: "documentation",
  });
  return `https://github.com/adarshaacharya/sajilo/issues/new?${query}`;
}

/**
 * The page as Markdown that stands on its own once pasted elsewhere: its title
 * and summary first, links to this site written out in full, and none of the
 * HTML that only lays the page out. A fold's label becomes a bold line, and
 * steps get the numbers the page draws beside them.
 */
export function docMarkdown(doc: Doc): string {
  let fenced = false;
  let inSteps = false;
  let step = 0;
  const lines: string[] = [];
  for (const line of (doc.body ?? "").split("\n")) {
    if (line.trimStart().startsWith("```")) fenced = !fenced;
    if (fenced) {
      lines.push(line);
      continue;
    }
    if (/^<div class="steps">/.test(line)) inSteps = true;
    else if (/^<\/div>/.test(line)) inSteps = false;
    if (/^<\/?(div|section|details)\b[^>]*>$/.test(line)) continue;
    const label = line.match(/^<summary>(.*)<\/summary>$/)?.[1];
    if (label) lines.push(`**${label}**`);
    else if (inSteps && line.startsWith("### ")) lines.push(`### ${++step}. ${line.slice(4)}`);
    else {
      lines.push(
        line
          .replace(/<span aria-hidden="true"[^>]*><\/span>\s*/g, "")
          .replaceAll("](/", "](https://sajilo.fyi/"),
      );
    }
  }
  const body = lines.join("\n").replace(/\n{3,}/g, "\n\n").trim();
  const soon = docSoon(doc);
  const note = soon ? `> **${soon.lead}** ${soon.text}\n\n` : "";
  return `# ${doc.data.title}\n\n${doc.data.description}\n\n${note}${body}\n`;
}

export interface TocEntry {
  slug: string;
  text: string;
  children: TocEntry[];
}

/** The page's sections, each with the subsections under it. */
export function tocOf(headings: MarkdownHeading[]): TocEntry[] {
  const toc: TocEntry[] = [];
  for (const { depth, slug, text } of headings) {
    const entry: TocEntry = { slug, text, children: [] };
    if (depth === 2) toc.push(entry);
    else if (depth === 3) toc.at(-1)?.children.push(entry);
  }
  return toc;
}

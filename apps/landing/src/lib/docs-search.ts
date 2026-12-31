import { type Doc, docHref } from "./docs";

/** One thing search can open: a page, or a section or fold inside one. */
export interface SearchEntry {
  id: number;
  href: string;
  /** The page's title. */
  page: string;
  /** The section's own heading; empty for the page itself. */
  section: string;
  /** For one of several choices ("Fedora"), the section it is a choice in
   * ("Uninstall"): the same choices can be in more than one. */
  under?: string;
  text: string;
  /** The page's `also` words: searched, never shown. */
  also?: string;
}

const ENTITIES: Record<string, string> = { amp: "&", lt: "<", gt: ">", quot: '"', apos: "'", nbsp: " " };

function decode(text: string): string {
  return text.replace(/&(?:#x([\da-f]+)|#(\d+)|(\w+));/gi, (all, hex, dec, name) => {
    if (hex) return String.fromCodePoint(parseInt(hex, 16));
    if (dec) return String.fromCodePoint(Number(dec));
    return ENTITIES[name] ?? all;
  });
}

/** Drawn on the page, but not something anyone would look for. */
const FURNITURE = [
  /<button\b.*?<\/button>/gs,
  /<svg\b.*?<\/svg>/gs,
  /<a class="heading-anchor".*?<\/a>/gs,
  /<span class="code-title">Terminal<\/span>/g,
];
/** Tags that sit inside a word or sentence; any other one ends it. */
const INLINE = new Set(["a", "code", "em", "kbd", "span", "strong"]);

/**
 * Splits pages into what search can open. Reads the page's finished HTML
 * rather than its Markdown, so every address is one the page really has.
 */
export function searchEntries(docs: Doc[]): SearchEntry[] {
  const entries: SearchEntry[] = [];
  for (const doc of docs) {
    const add = (hash: string): SearchEntry => {
      const entry: SearchEntry = { id: entries.length, href: docHref(doc) + hash, page: doc.data.title, section: "", text: "" };
      entries.push(entry);
      return entry;
    };
    const top = add("");
    top.text = `${doc.data.description} `;
    top.also = doc.data.also?.join(" ");

    let html = doc.rendered?.html;
    if (!html) throw new Error(`${doc.id} has no HTML to search`);
    for (const pattern of FURNITURE) html = html.replace(pattern, "");

    let current = top;
    /** Where the text goes back to once a fold ends. */
    let around: SearchEntry | undefined;
    let naming = false;
    /** The "##" section being read. */
    let main: SearchEntry | undefined;
    for (const [, closing, tag, attributes, text] of html.matchAll(/<(\/?)([a-z][a-z\d]*)([^>]*)>|([^<]+)/g)) {
      if (text !== undefined) {
        if (naming) current.section += decode(text);
        else current.text += decode(text);
        continue;
      }
      const id = attributes!.match(/\bid="([^"]+)"/)?.[1];
      if (/^h[2-4]$/.test(tag!)) {
        naming = !closing;
        if (!closing && id) {
          current = add(`#${id}`);
          if (tag === "h2") main = current;
          else if (tag === "h4" && main) current.under = main.section.trim();
        }
      } else if (tag === "summary") {
        naming = !closing;
      } else if (tag === "details") {
        if (closing) current = around ?? current;
        else if (id) {
          around = current;
          current = add(`#${id}`);
        }
      } else if (!INLINE.has(tag!)) current.text += " ";
    }
  }
  for (const entry of entries) {
    entry.section = entry.section.replace(/\s+/g, " ").trim();
    entry.text = entry.text.replace(/\s+/g, " ").trim();
  }
  return entries;
}

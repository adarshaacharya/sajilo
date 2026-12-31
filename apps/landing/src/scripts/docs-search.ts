// The docs search. Runs here in the browser over `/docs/search.json`, which is
// loaded, with the search library, only once someone goes to use it.
import type MiniSearch from "minisearch";
import type { SearchResult } from "minisearch";
import type { SearchEntry } from "../lib/docs-search";

const dialog = document.querySelector<HTMLDialogElement>("#docs-search")!;
const input = dialog.querySelector("input")!;
const list = dialog.querySelector<HTMLElement>(".search-results")!;
const note = dialog.querySelector<HTMLElement>(".search-note")!;

/** Most results shown, and most from any one page. */
const SHOWN = 20;
const PER_PAGE = 5;

// ---------- The index ----------
interface Index {
  entries: SearchEntry[];
  mini: MiniSearch<SearchEntry>;
}
let index: Index | undefined;
let loading: Promise<void> | undefined;

function load(): Promise<void> {
  loading ??= (async () => {
    const [{ default: MiniSearch }, response] = await Promise.all([import("minisearch"), fetch("/docs/search.json")]);
    if (!response.ok) throw new Error(`Search answered ${response.status}`);
    const entries = (await response.json()) as SearchEntry[];
    const mini = new MiniSearch<SearchEntry>({
      fields: ["heading", "under", "page", "text", "also"],
      // A page's own title is its heading, as a section's is.
      extractField: (entry, field) =>
        String((field === "heading" ? entry.section || entry.page : entry[field as keyof SearchEntry]) ?? ""),
    });
    mini.addAll(entries);
    index = { entries, mini };
  })();
  // A failed load is tried again the next time it is needed.
  loading.catch(() => (loading = undefined));
  return loading;
}

// ---------- Finding ----------
/** Words of a question that say nothing about what is being asked. */
const FILLER = new Set(
  "a an and are be can do does for from how i in is it my of on or the this to use what when where which why will with you".split(" "),
);

function find({ entries, mini }: Index, query: string): SearchResult[] {
  const words = query.split(/\s+/);
  const telling = words.filter((word) => !FILLER.has(word.toLowerCase()));
  const text = (telling.length > 0 ? telling : words).join(" ");
  const options = {
    prefix: true,
    boost: { heading: 4, under: 2, page: 2, also: 3 },
    // A page named for the search comes before a section of another.
    boostDocument: (id: number) => (entries[id]!.section ? 1 : 1.5),
  };
  // One slip in a longer word; in a short one it is a different word.
  const forgiving = { ...options, fuzzy: (term: string) => (term.length > 4 ? 1 : false) };
  // Every word as typed; then with a slip forgiven; then whatever has the most
  // of the words.
  let results = mini.search(text, { ...options, combineWith: "AND" });
  if (results.length === 0) results = mini.search(text, { ...forgiving, combineWith: "AND" });
  if (results.length === 0) results = mini.search(text, forgiving);

  const seen = new Map<string, number>();
  return results
    .filter(({ id }) => {
      const { page } = entries[id]!;
      seen.set(page, (seen.get(page) ?? 0) + 1);
      return seen.get(page)! <= PER_PAGE;
    })
    .slice(0, SHOWN);
}

// ---------- Drawing ----------
const WORD = /[\p{L}\p{N}\p{M}]+/gu;

/** The text, with each word the search matched marked. */
function marked(text: string, terms: Set<string>): Node[] {
  const nodes: Node[] = [];
  let from = 0;
  for (const match of text.matchAll(WORD)) {
    if (!terms.has(match[0].toLowerCase())) continue;
    const mark = document.createElement("mark");
    mark.textContent = match[0];
    nodes.push(new Text(text.slice(from, match.index)), mark);
    from = match.index + match[0].length;
  }
  nodes.push(new Text(text.slice(from)));
  return nodes;
}

/** The part of the text with the most matched words close together. */
function excerpt(text: string, terms: Set<string>): string {
  const REACH = 110;
  const hits = [...text.matchAll(WORD)]
    .map((match) => ({ at: match.index, word: match[0].toLowerCase() }))
    .filter(({ word }) => terms.has(word));
  let best = 0;
  let most = 0;
  hits.forEach(({ at }, i) => {
    const near = new Set(hits.slice(i).filter((hit) => hit.at < at + REACH).map((hit) => hit.word)).size;
    if (near > most) [best, most] = [at, near];
  });
  // Start a few words before it, never in the middle of one.
  const start = best < 32 ? 0 : text.indexOf(" ", best - 26) + 1;
  return (start > 0 ? "… " : "") + text.slice(start, start + 220);
}

function span(className: string, ...children: Node[]): HTMLSpanElement {
  const el = document.createElement("span");
  el.className = className;
  el.append(...children);
  return el;
}

function option(entry: SearchEntry, terms: Set<string>, i: number): HTMLAnchorElement {
  const link = document.createElement("a");
  link.className = "search-hit";
  link.href = entry.href;
  link.id = `docs-search-${i}`;
  link.role = "option";
  link.tabIndex = -1;
  const where = document.createElement("div");
  where.className = "search-where";
  if (entry.section) {
    // "Bazar: prices, NEPSE, IPOs and funds" is just Bazar beside a section.
    const page = entry.page.split(/: | \(/)[0]!;
    const name = entry.under ? `${entry.under}: ${entry.section}` : entry.section;
    where.append(span("search-page", ...marked(page, terms)), ...marked(name, terms));
  } else where.append(...marked(entry.page, terms));
  link.append(where);
  if (entry.text) link.append(span("search-text", ...marked(excerpt(entry.text, terms), terms)));
  return link;
}

let selected = -1;
function select(i: number, scroll = true) {
  list.children[selected]?.setAttribute("aria-selected", "false");
  selected = i;
  const hit = list.children[i];
  hit?.setAttribute("aria-selected", "true");
  if (hit) input.setAttribute("aria-activedescendant", hit.id);
  else input.removeAttribute("aria-activedescendant");
  if (scroll) hit?.scrollIntoView({ block: "nearest" });
}

function say(...message: (Node | string)[]) {
  note.replaceChildren(...message);
  note.hidden = message.length === 0;
}

function draw() {
  if (!index) return;
  const query = input.value.trim();
  const { entries } = index;
  // Before anything is typed, every page, in reading order.
  const hits = query
    ? find(index, query).map(({ id, match }) => ({ entry: entries[id]!, terms: new Set(Object.keys(match)) }))
    : entries.filter((entry) => !entry.section).map((entry) => ({ entry, terms: new Set<string>() }));
  list.replaceChildren(...hits.map(({ entry, terms }, i) => option(entry, terms, i)));
  list.scrollTop = 0;
  input.ariaExpanded = String(hits.length > 0);
  select(hits.length > 0 ? 0 : -1, false);
  if (hits.length > 0) return say();
  const ask = document.createElement("a");
  ask.href = "/report";
  ask.textContent = "Ask us";
  say(`Nothing found for “${query}”. `, ask, ".");
}

async function ready() {
  if (index) return draw();
  say("Loading…");
  try {
    await load();
    draw();
  } catch {
    const again = document.createElement("button");
    again.type = "button";
    again.textContent = "Try again";
    again.addEventListener("click", () => {
      input.focus();
      void ready();
    });
    say("Search couldn’t load. ", again);
  }
}

// ---------- Opening and closing ----------
const mac = /Mac|iPhone|iPad/.test(navigator.platform);
for (const keys of document.querySelectorAll("[data-search-keys]")) keys.textContent = mac ? "⌘K" : "Ctrl K";

function open() {
  if (dialog.open) return;
  dialog.showModal();
  input.focus();
  input.select();
  void ready();
}

for (const button of document.querySelectorAll("[data-search-open]")) {
  button.addEventListener("click", open);
  // Loaded as the pointer arrives, so the results are there on the click.
  button.addEventListener("pointerenter", () => void load().catch(() => {}));
}
addEventListener("keydown", (event) => {
  if (event.key.toLowerCase() !== "k" || !(mac ? event.metaKey : event.ctrlKey) || event.shiftKey || event.altKey) return;
  // Another dialog is up: leave it be.
  if (!dialog.open && document.querySelector("dialog[open]")) return;
  event.preventDefault();
  if (dialog.open) dialog.close();
  else open();
});

dialog.addEventListener("click", (event) => {
  const target = event.target as Element;
  // The dialog has no padding, so a click on it is one on the backdrop.
  if (target === dialog || target.closest(".search-x")) return dialog.close();
  const hit = target.closest<HTMLAnchorElement>(".search-hit");
  if (!hit || event.metaKey || event.ctrlKey || event.shiftKey) return;
  dialog.close();
  // Already at this address, so nothing would announce it: the page still has
  // to open the tab or fold it points into.
  if (hit.href === location.href) dispatchEvent(new HashChangeEvent("hashchange"));
});

input.addEventListener("input", () => void ready());
input.addEventListener("keydown", (event) => {
  // Enter that only finishes a word in an input method isn't a choice.
  if (event.isComposing) return;
  const count = list.children.length;
  if (event.key === "Enter") {
    event.preventDefault();
    (list.children[selected] as HTMLElement | undefined)?.click();
  } else if (count > 0 && (event.key === "ArrowDown" || event.key === "ArrowUp")) {
    event.preventDefault();
    select((selected + (event.key === "ArrowDown" ? 1 : -1) + count) % count);
  }
});
list.addEventListener("pointermove", (event) => {
  const hit = (event.target as Element).closest(".search-hit");
  const i = hit ? [...list.children].indexOf(hit) : -1;
  if (i >= 0 && i !== selected) select(i, false);
});

// What a docs page does once it is open: copying (the page, a code block, a
// section's link) and marking the section being read.

/** How long a button says "copied" before it goes back. */
const SHOWN = 1600;

function flash(el: HTMLElement) {
  el.dataset.copied = "";
  setTimeout(() => delete el.dataset.copied, SHOWN);
}

// ---------- Sections that moved ----------
// An old link to a section that is on another page now goes there.
const moved = document.querySelector<HTMLElement>("[data-moved]")?.dataset.moved;
const movedTo = moved && (JSON.parse(moved) as Record<string, string>)[decodeURIComponent(location.hash.slice(1))];
if (movedTo) location.replace(movedTo);

// ---------- One of several ----------
// Each choice's heading becomes a tab. Picking one picks it everywhere on the
// page, so a reader on Hyprland says so once.
interface Choices {
  tabs: HTMLButtonElement[];
  panels: HTMLElement[];
}
const picks: Choices[] = [];

function choose(name: string) {
  for (const { tabs, panels } of picks) {
    const at = tabs.findIndex((tab) => tab.textContent === name);
    if (at < 0) continue;
    tabs.forEach((tab, i) => {
      tab.ariaSelected = String(i === at);
      tab.tabIndex = i === at ? 0 : -1;
      panels[i]!.hidden = i !== at;
    });
  }
}

document.querySelectorAll<HTMLElement>(".prose .pick").forEach((pick, n) => {
  const panels = [...pick.querySelectorAll<HTMLElement>(":scope > section")];
  const list = document.createElement("div");
  list.className = "tabs";
  list.role = "tablist";
  list.ariaLabel = pick.getAttribute("aria-label");
  const tabs = panels.map((panel, i) => {
    const tab = document.createElement("button");
    tab.type = "button";
    tab.role = "tab";
    tab.id = `pick-${n}-${i}`;
    tab.textContent = panel.querySelector("h4")?.textContent ?? "";
    panel.id ||= `pick-${n}-${i}-panel`;
    panel.role = "tabpanel";
    panel.setAttribute("aria-labelledby", tab.id);
    tab.setAttribute("aria-controls", panel.id);
    tab.addEventListener("click", () => {
      // Picks further up may change height; keep this one where it was.
      const before = list.getBoundingClientRect().top;
      choose(tab.textContent ?? "");
      scrollBy({ top: list.getBoundingClientRect().top - before, behavior: "instant" });
    });
    return tab;
  });
  list.addEventListener("keydown", (event) => {
    const by = { ArrowRight: 1, ArrowLeft: -1 }[event.key];
    if (!by) return;
    event.preventDefault();
    const next = tabs.at((tabs.indexOf(document.activeElement as HTMLButtonElement) + by) % tabs.length)!;
    next.click();
    next.focus();
  });
  list.append(...tabs);
  pick.prepend(list);
  pick.dataset.ready = "";
  picks.push({ tabs, panels });
  choose(tabs[0]?.textContent ?? "");
});

/** Opens whatever the address points into: a choice that isn't picked, or a
 * fold that is closed. */
function reveal() {
  const target = document.getElementById(decodeURIComponent(location.hash.slice(1)));
  const panel = target?.closest<HTMLElement>(".pick > section");
  const fold = target?.closest("details");
  if (fold) fold.open = true;
  if (panel) choose(panel.querySelector("h4")?.textContent ?? "");
  // A tab's own heading isn't drawn, so the tabs are what to scroll to.
  if (panel) panel.closest(".pick")!.scrollIntoView();
}
addEventListener("hashchange", reveal);
reveal();

// ---------- Copy the page ----------
const page = document.querySelector<HTMLButtonElement>("[data-copy-page]");
if (page) {
  const tip = page.querySelector<HTMLElement>(".copy-tip")!;
  let loading: Promise<string> | undefined;
  const markdown = () => {
    loading ??= fetch(page.dataset.copyPage!).then((response) => {
      if (!response.ok) throw new Error(`Markdown answered ${response.status}`);
      return response.text();
    });
    // A failed load is tried again on the next press.
    loading.catch(() => (loading = undefined));
    return loading;
  };
  // Fetched as the pointer arrives, so the press itself is instant.
  page.addEventListener("pointerenter", () => void markdown().catch(() => {}));
  page.addEventListener("focus", () => void markdown().catch(() => {}));

  const copy = async () => {
    // Safari only lets a page copy during the press itself, so the text is
    // handed over as a promise rather than waited for first.
    if (typeof ClipboardItem !== "undefined" && navigator.clipboard?.write) {
      const blob = markdown().then((text) => new Blob([text], { type: "text/plain" }));
      await navigator.clipboard.write([new ClipboardItem({ "text/plain": blob })]);
    } else {
      await navigator.clipboard.writeText(await markdown());
    }
  };
  page.addEventListener("click", async () => {
    try {
      await copy();
      flash(page);
      tip.textContent = "Copied";
    } catch {
      tip.textContent = "Couldn’t copy";
    }
    setTimeout(() => (tip.textContent = tip.dataset.idle!), SHOWN);
  });
}

// ---------- Copy a code block ----------
for (const button of document.querySelectorAll<HTMLButtonElement>("[data-copy-code]")) {
  button.addEventListener("click", () => {
    const code = button.closest(".code")?.querySelector("pre")?.textContent ?? "";
    navigator.clipboard?.writeText(code).then(() => flash(button), () => {});
  });
}

// ---------- Link to a section ----------
// A heading's "#": go to the section as any link does, and copy its address,
// so sharing a section is one click.
for (const anchor of document.querySelectorAll<HTMLAnchorElement>(".prose .heading-anchor")) {
  anchor.addEventListener("click", () => {
    navigator.clipboard?.writeText(anchor.href).then(() => flash(anchor), () => {});
  });
}

// ---------- Where the reader is ----------
const rail = document.querySelector<HTMLElement>(".docs-rail .toc");
const headings = [...document.querySelectorAll<HTMLElement>(".prose :is(h2, h3)[id]")];
if (rail && headings.length > 0) {
  /** A heading is being read once it has come this near the top. */
  const LINE = 130;
  const links = new Map(
    [...rail.querySelectorAll("a")].map((link) => [decodeURIComponent(link.hash.slice(1)), link]),
  );
  let current: HTMLAnchorElement | undefined;
  const mark = () => {
    const ended = innerHeight + scrollY >= document.documentElement.scrollHeight - 2;
    const at = ended ? headings.at(-1) : headings.findLast((heading) => heading.getBoundingClientRect().top <= LINE);
    const link = links.get((at ?? headings[0]!).id);
    if (link === current) return;
    current?.removeAttribute("aria-current");
    link?.setAttribute("aria-current", "location");
    current = link;
    // Keep it in sight in a list longer than its column, without moving the page.
    const box = rail.parentElement!;
    if (link && box.scrollHeight > box.clientHeight) {
      box.scrollTo({ top: link.offsetTop - box.clientHeight / 2, behavior: "smooth" });
    }
  };
  let waiting = false;
  addEventListener(
    "scroll",
    () => {
      if (waiting) return;
      waiting = true;
      requestAnimationFrame(() => {
        waiting = false;
        mark();
      });
    },
    { passive: true },
  );
  mark();
}

// The sidebar opens with this page's link in view, however far down it is.
const side = document.querySelector<HTMLElement>(".docs-side-nav");
const here = side?.querySelector<HTMLElement>('[aria-current="page"]');
if (side && here && here.offsetTop + here.offsetHeight > side.clientHeight) {
  side.scrollTop = here.offsetTop - side.clientHeight / 2;
}

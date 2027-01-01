/** Marks the section being read in a page's list of sections (`Toc.astro`). */
export function markReading(list: HTMLElement | null, sections: string) {
  const headings = [...document.querySelectorAll<HTMLElement>(sections)];
  if (!list || headings.length === 0) return;
  /** A heading is being read once it has come this near the top. */
  const LINE = 130;
  const links = new Map(
    [...list.querySelectorAll("a")].map((link) => [decodeURIComponent(link.hash.slice(1)), link]),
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
    const box = list.parentElement!;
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

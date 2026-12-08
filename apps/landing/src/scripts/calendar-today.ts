/**
 * Marks today on a calendar page. The page is built once and served for
 * months, so "today" is the visitor's: their date in Nepal, matched against
 * the English dates the page already prints. Nothing is converted here.
 */
export function nepalToday(): string {
  // en-CA formats as YYYY-MM-DD.
  return new Intl.DateTimeFormat("en-CA", { timeZone: "Asia/Kathmandu" }).format(new Date());
}

export function markToday(): void {
  const today = nepalToday();
  for (const el of document.querySelectorAll<HTMLElement>(`[data-ad="${today}"]`)) {
    el.classList.add("is-today");
    el.setAttribute("aria-current", "date");
  }
}

/** Points every `[data-this-month]` link at the month today falls in, using
 * the spans the page embeds in `#month-spans`. */
export function linkThisMonth(): void {
  const source = document.getElementById("month-spans");
  if (!source) return;
  const spans = JSON.parse(source.textContent ?? "[]") as { href: string; from: string; to: string }[];
  const today = nepalToday();
  const current = spans.find((s) => s.from <= today && today <= s.to);
  if (!current) return;
  for (const a of document.querySelectorAll<HTMLAnchorElement>("[data-this-month]")) {
    a.href = current.href;
    a.hidden = false;
  }
}

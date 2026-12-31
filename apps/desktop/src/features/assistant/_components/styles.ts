/** Classes that more than one part of the assistant's window wears. */

/** The window, and the small one that plays on its page. The plain class is
 * for `index.css`, which stills it for whoever wants no motion. */
export const WINDOW =
  "assistant flex cursor-default flex-col overflow-hidden border border-[color-mix(in_srgb,var(--color-text)_17%,var(--color-surface))] font-(family-name:--font-ui) text-[13px] leading-5 text-text antialiased select-none";

/** Its colour where the system blurs what is behind it. As thin as it can be
 * while plain text still reads at 4.5:1 with pure white or black behind it,
 * before the system's own tint, which only helps. The quietest text takes one
 * step up for that. */
export const GLASS = "bg-surface/83 [--color-text-muted:var(--color-text-secondary)]";

/** What is said, while it is. Laid out from its end, so that the last lines
 * show of a very long request. */
export const WORDS =
  "flex max-h-[156px] min-w-0 flex-1 flex-col justify-end overflow-hidden leading-[26px] wrap-break-word";

/** The one round thing to press: gold, or quiet while a change waits. */
export const ROUND =
  "relative inline-flex size-[34px] shrink-0 items-center justify-center rounded-full transition-transform duration-100 active:scale-93 disabled:opacity-45";
export const GOLD =
  "bg-accent-fill text-accent-ink hover:bg-[color-mix(in_srgb,var(--color-accent-fill)_88%,var(--color-text))]";
export const QUIET = "bg-text/9 text-text-secondary hover:text-text";

/** What can be done next, in the last row. */
export const ACT =
  "inline-flex h-[30px] min-w-0 animate-[assistant-fade_180ms_ease-out] items-center gap-[7px] rounded-md px-[9px] whitespace-nowrap disabled:opacity-50";
export const TONES = {
  quiet: "text-text-secondary hover:bg-text/9 hover:text-text",
  main: "font-medium text-text hover:bg-text/9",
  /** The yes to a change, and only that. */
  gold: `font-semibold ${GOLD}`,
};

export const TITLE = "text-[18px] leading-7 font-semibold wrap-anywhere";

/** The answer itself. The line leaves room for the marks over and under
 * Devanagari. */
export const ANSWER =
  "min-w-0 text-[30px] leading-[42px] font-semibold tracking-[-0.015em] wrap-anywhere tabular-nums in-data-example:text-[27px]!";
/** How far a price moved, beside it. */
export const CHANGE =
  "ml-2.5 inline-block text-[14px] tracking-[0] whitespace-nowrap in-data-example:ml-2 in-data-example:text-[12px]!";

/** A row of several: its name, and what is asked of it at the far end. */
export const ROW = "flex items-baseline justify-between gap-4 py-[5px]";
export const ROW_NAME = "truncate text-[15px] font-medium";

/** What a change was understood as: pressed or written over where it is
 * wrong. */
export const WHAT =
  "-mx-2 block max-w-[calc(100%+16px)] rounded-md px-2 text-left wrap-anywhere hover:bg-text/6";
export const WHAT_NAME = "py-px text-[20px] leading-[30px] font-semibold";
/** On what wasn't said clearly. */
export const UNSURE = "inset-ring-[1.5px] inset-ring-accent-mark";

/** One of a few to pick from. */
export const CHOICE =
  "-mx-2 flex min-h-[46px] w-[calc(100%+16px)] items-center gap-3 rounded-lg bg-text/8 px-3 py-1.5 text-left hover:bg-text/13";

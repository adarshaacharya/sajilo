import { useLayoutEffect } from "react";
import { api } from "./ipc";
import { isLinux } from "./platform";

/** Every card's width; `card_window::WIDTH` in the shell. */
const CARD_WIDTH = 380;
/** How long a Linux card's height must hold still before its one sizing. */
const SETTLE_MS = 250;

/** A card's own window, fitted to what it holds: the same card can be one
 * line of text in English and two in Nepali, and a fixed height leaves either
 * a gap or a clipped button. */
export function useFitWindow(element: HTMLElement | null) {
  useLayoutEffect(() => {
    if (!element) return;
    // Linux sizes a card's window once, before showing it, and won't resize
    // it after (see `card_window::HEIGHT`): anything that grows later scrolls.
    // Capped only once fitted, so the first measure sees the full height.
    // The scrollbar stays hidden: rounding can leave the card a pixel taller
    // than its window, and GTK would draw a full-height bar for that pixel.
    const cap = () => {
      if (!isLinux) return;
      element.style.maxHeight = "100vh";
      element.style.overflowY = "auto";
      element.classList.add("fit-card-capped");
    };
    // A Linux card's window is still hidden when the page first measures, and
    // WebKitGTK lays out a hidden page at zero width: every word wraps and the
    // card measures twice its height. Lay it out at the card's width instead.
    const root = document.documentElement;
    const unhiddenWidth = () => root.style.removeProperty("width");
    if (isLinux && window.innerWidth === 0) root.style.width = `${CARD_WIDTH}px`;
    // The window opens before it knows the card's height, so the card stays
    // out of sight until its window fits it, rather than showing cut off and
    // then jumping. Hidden, it still lays out and can be measured.
    element.style.visibility = "hidden";
    const reveal = () =>
      requestAnimationFrame(() => {
        cap();
        unhiddenWidth();
        element.style.removeProperty("visibility");
      });
    let timer: ReturnType<typeof setTimeout> | undefined;
    const fit = (tries = 0) => {
      clearTimeout(timer);
      // Linux gets a couple of spare pixels: its one size can't be corrected,
      // and a card a fraction too tall shows a scrollbar for nothing.
      const height = Math.ceil(element.getBoundingClientRect().height) + (isLinux ? 2 : 0);
      // The shell sizes it, so a card that grows can move up rather than
      // run off the bottom of the screen.
      api.fitCard(height).then(reveal, reveal);
      // Some window managers (GTK on Linux) apply a resize late or not at
      // all; check the window really took the height, and ask again if not.
      timer = setTimeout(() => {
        if (window.innerHeight + 1 < height && tries < 5) fit(tries + 1);
      }, 150);
    };
    // Linux gets one size, so it waits for the card to settle first: parts
    // like the tip below the buttons load a moment after the rest.
    let settle: ReturnType<typeof setTimeout> | undefined;
    let sized = false;
    const measure = () => {
      if (!isLinux || sized) return fit();
      clearTimeout(settle);
      settle = setTimeout(() => {
        sized = true;
        fit();
      }, SETTLE_MS);
    };
    measure();
    const observer = new ResizeObserver(() => measure());
    observer.observe(element);
    return () => {
      clearTimeout(settle);
      clearTimeout(timer);
      observer.disconnect();
    };
  }, [element]);
}

import { useLayoutEffect } from "react";
import { api } from "./ipc";
import { isLinux } from "./platform";

/** A card's own window, fitted to what it holds: the same card can be one
 * line of text in English and two in Nepali, and a fixed height leaves either
 * a gap or a clipped button. */
export function useFitWindow(element: HTMLElement | null) {
  useLayoutEffect(() => {
    if (!element) return;
    // Linux sizes a card's window once, before showing it, and won't resize
    // it after (see `card_window::HEIGHT`): anything that grows later scrolls.
    // Capped only once fitted, so the first measure sees the full height.
    const cap = () => {
      if (!isLinux) return;
      element.style.maxHeight = "100vh";
      element.style.overflowY = "auto";
    };
    // The window opens before it knows the card's height, so the card stays
    // out of sight until its window fits it, rather than showing cut off and
    // then jumping. Hidden, it still lays out and can be measured.
    element.style.visibility = "hidden";
    const reveal = () =>
      requestAnimationFrame(() => {
        cap();
        element.style.removeProperty("visibility");
      });
    let timer: ReturnType<typeof setTimeout> | undefined;
    const fit = (tries = 0) => {
      clearTimeout(timer);
      const height = Math.ceil(element.getBoundingClientRect().height);
      // The shell sizes it, so a card that grows can move up rather than
      // run off the bottom of the screen.
      api.fitCard(height).then(reveal, reveal);
      // Some window managers (GTK on Linux) apply a resize late or not at
      // all; check the window really took the height, and ask again if not.
      timer = setTimeout(() => {
        if (window.innerHeight + 1 < height && tries < 5) fit(tries + 1);
      }, 150);
    };
    fit();
    const observer = new ResizeObserver(() => fit());
    observer.observe(element);
    return () => {
      clearTimeout(timer);
      observer.disconnect();
    };
  }, [element]);
}

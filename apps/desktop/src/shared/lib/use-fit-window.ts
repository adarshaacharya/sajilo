import { useLayoutEffect } from "react";
import { api } from "./ipc";
import { pageZoom } from "./page-zoom";
import { isLinux } from "./platform";

/** Every card's width; `card_window::WIDTH` in the shell. */
const CARD_WIDTH = 380;
/** How long a Linux card's height must hold still before it is first shown. */
const SETTLE_MS = 250;

/** A card's own window, fitted to what it holds: the same card can be one
 * line of text in English and two in Nepali, and a fixed height leaves either
 * a gap or a clipped button. */
export function useFitWindow(element: HTMLElement | null) {
  useLayoutEffect(() => {
    if (!element) return;
    // A Linux card's window is still hidden when the page first measures, and
    // WebKitGTK lays a hidden page out at whatever width it likes (zero, on
    // GNOME): words wrap wrongly and the card measures the wrong height. Lay
    // it out at the card's width until it is shown, in the page's own pixels
    // once its zoom is known (see `pageZoom`).
    const root = document.documentElement;
    let zoom = 1;
    const layWidth = () => {
      if (isLinux) root.style.width = `${CARD_WIDTH / zoom}px`;
    };
    layWidth();
    // The window opens before it knows the card's height, so the card stays
    // out of sight until its window fits it, rather than showing cut off and
    // then jumping. Hidden, it still lays out and can be measured.
    element.style.visibility = "hidden";
    const reveal = () =>
      requestAnimationFrame(() => {
        root.style.removeProperty("width");
        element.style.removeProperty("visibility");
      });
    let timer: ReturnType<typeof setTimeout> | undefined;
    const fit = (tries = 0) => {
      clearTimeout(timer);
      // Linux gets a couple of spare pixels, so a card a fraction short
      // doesn't clip its last line between one resize and the next.
      const height = Math.ceil(element.getBoundingClientRect().height) + (isLinux ? 2 : 0);
      // The shell sizes it, in the window's pixels, so a card that grows can
      // move up rather than run off the bottom of the screen.
      api.fitCard(Math.ceil(height * zoom)).then(reveal, reveal);
      // Some window managers apply a resize late or not at all; check the
      // window really took the height, and ask again if not.
      timer = setTimeout(() => {
        if (window.innerHeight + 1 < height && tries < 5) fit(tries + 1);
      }, 150);
    };
    // A Linux card is shown only once sized, so its first size waits for the
    // card to hold still: parts like the tip below the buttons load a moment
    // after the rest, and showing before them means a visible jump.
    let settle: ReturnType<typeof setTimeout> | undefined;
    let sized = false;
    let cancelled = false;
    const zoomed = pageZoom().then((found) => {
      zoom = found;
      layWidth();
    });
    const measure = () => {
      if (!isLinux || sized) return fit();
      clearTimeout(settle);
      settle = setTimeout(() => {
        void zoomed.then(() => {
          if (cancelled || sized) return;
          sized = true;
          fit();
        });
      }, SETTLE_MS);
    };
    measure();
    // Elsewhere the first fit didn't wait for the zoom; fit again with it.
    if (!isLinux) void zoomed.then(() => !cancelled && fit());
    const observer = new ResizeObserver(() => measure());
    observer.observe(element);
    return () => {
      cancelled = true;
      clearTimeout(settle);
      clearTimeout(timer);
      observer.disconnect();
    };
  }, [element]);
}

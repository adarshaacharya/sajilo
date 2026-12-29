import { useLayoutEffect, useRef, useState } from "react";
import { api } from "../../../shared/lib/ipc";
import { pageZoom } from "../../../shared/lib/page-zoom";
import { isLinux } from "../../../shared/lib/platform";

/** The window's hairline, above and below the page it scrolls. */
const BORDERS = 2;
const SHRINK_AFTER_MS = 500;

/**
 * `element` is the page, with the bar as its first child.
 *
 * Keeps the assistant's window as tall as what it shows, which changes with
 * every step: the bar, then an answer, then a plan with its fields. With
 * `slowly`, it gets shorter only a moment later.
 *
 * Returns whether the window opens upwards, over its bar.
 */
export function useFitHeight(element: HTMLElement | null, slowly: boolean): boolean {
  const [up, setUp] = useState(false);
  const slow = useRef(slowly);
  slow.current = slowly;
  useLayoutEffect(() => {
    if (!element) return;
    let zoom = 1;
    let live = true;
    let shown = 0;
    let shrinking: number | undefined;
    const fit = () => {
      const wanted = inWindow(element, zoom);
      const bar = element.firstElementChild;
      const apply = () => {
        shown = wanted;
        api
          .assistantFit(wanted, bar ? inWindow(bar, zoom) : wanted)
          .then((opensUp) => live && setUp(opensUp))
          .catch(() => {});
      };
      window.clearTimeout(shrinking);
      if (wanted >= shown || !slow.current) apply();
      else shrinking = window.setTimeout(apply, SHRINK_AFTER_MS);
    };
    fit();
    // Measured in the page's pixels, sized in the window's; see `pageZoom`.
    void pageZoom().then((found) => {
      zoom = found;
      if (live && zoom !== 1) fit();
    });
    const observer = new ResizeObserver(fit);
    observer.observe(element);
    return () => {
      live = false;
      window.clearTimeout(shrinking);
      observer.disconnect();
    };
  }, [element]);
  return up;
}

/** With the window's border. A couple of spare pixels on Linux, so a fraction
 * short never clips. */
function inWindow(element: Element, zoom: number): number {
  const height = Math.ceil(element.getBoundingClientRect().height) + BORDERS + (isLinux ? 2 : 0);
  return Math.ceil(height * zoom);
}

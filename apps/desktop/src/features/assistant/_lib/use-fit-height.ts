import { useLayoutEffect } from "react";
import { api } from "../../../shared/lib/ipc";
import { pageZoom } from "../../../shared/lib/page-zoom";
import { isLinux } from "../../../shared/lib/platform";

/** The window's hairline, above and below the page it scrolls. */
const BORDERS = 2;

/** Keeps the assistant's window as tall as what it shows, which changes with
 * every step: a text box, then an answer, then a plan with its fields. */
export function useFitHeight(element: HTMLElement | null) {
  useLayoutEffect(() => {
    if (!element) return;
    let zoom = 1;
    let live = true;
    const fit = () => {
      // And its border. A couple of spare pixels on Linux, so a fraction
      // short never clips.
      const height =
        Math.ceil(element.getBoundingClientRect().height) + BORDERS + (isLinux ? 2 : 0);
      api.assistantFit(Math.ceil(height * zoom)).catch(() => {});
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
      observer.disconnect();
    };
  }, [element]);
}

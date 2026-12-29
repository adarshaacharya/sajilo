import { useLayoutEffect } from "react";
import { api } from "../../../shared/lib/ipc";
import { pageZoom } from "../../../shared/lib/page-zoom";
import { isLinux } from "../../../shared/lib/platform";

/** The window's hairline, above and below the page it scrolls. */
const BORDERS = 2;
/** The window gets shorter only after this. What shows does so at once, but a
 * double click on Save would land its second click below the window, which
 * counts as clicking away and takes Undo with it. */
const SHRINK_AFTER_MS = 500;

/** Keeps the assistant's window as tall as what it shows, which changes with
 * every step: a text box, then an answer, then a plan with its fields. */
export function useFitHeight(element: HTMLElement | null) {
  useLayoutEffect(() => {
    if (!element) return;
    let zoom = 1;
    let live = true;
    let shown = 0;
    let shrinking: number | undefined;
    const fit = () => {
      // And its border. A couple of spare pixels on Linux, so a fraction
      // short never clips.
      const height =
        Math.ceil(element.getBoundingClientRect().height) + BORDERS + (isLinux ? 2 : 0);
      const wanted = Math.ceil(height * zoom);
      const apply = () => {
        shown = wanted;
        api.assistantFit(wanted).catch(() => {});
      };
      window.clearTimeout(shrinking);
      if (wanted >= shown) apply();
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
}

import { useLayoutEffect, useRef, useState } from "react";
import { api } from "../../../shared/lib/ipc";
import { useMotionEnabled } from "../../../shared/lib/motion";
import { pageZoom } from "../../../shared/lib/page-zoom";
import { isLinux } from "../../../shared/lib/platform";

/** The window's hairline, above and below what it holds. */
const BORDERS = 2;
const SHRINK_AFTER_MS = 500;

/**
 * Keeps the assistant's window as tall as what it shows, which changes with
 * every step. `bar` are the parts that are always there, `body` is what came
 * of a request, between them. With `slowly`, it gets shorter only a moment
 * later.
 *
 * The page fills the window whatever its height, so while the window grows
 * the last row moves down with its edge and uncovers the body.
 *
 * Returns whether the window opens upwards, over its bar.
 */
export function useFitHeight(
  bar: readonly (HTMLElement | null)[],
  body: HTMLElement | null,
  slowly: boolean,
): boolean {
  const [up, setUp] = useState(false);
  const moves = useMotionEnabled();
  const now = useRef({ slowly, moves });
  now.current = { slowly, moves };
  const [first, last] = bar;
  useLayoutEffect(() => {
    if (!first || !last || !body) return;
    let zoom = 1;
    let live = true;
    let shown = 0;
    let shrinking: number | undefined;
    // A couple of spare pixels on Linux, so a fraction short never clips.
    const inWindow = (height: number) =>
      Math.ceil((Math.ceil(height) + BORDERS + (isLinux ? 2 : 0)) * zoom);
    const fit = () => {
      const fixed = heightOf(first) + heightOf(last);
      const wanted = inWindow(fixed + heightOf(body));
      if (wanted === shown) return window.clearTimeout(shrinking);
      const apply = () => {
        const smoothly = shown > 0 && now.current.moves;
        shown = wanted;
        api
          .assistantFit(wanted, inWindow(fixed), smoothly)
          .then((opensUp) => live && setUp(opensUp))
          .catch(() => {});
      };
      window.clearTimeout(shrinking);
      if (wanted >= shown || !now.current.slowly) apply();
      else shrinking = window.setTimeout(apply, SHRINK_AFTER_MS);
    };
    fit();
    // Measured in the page's pixels, sized in the window's; see `pageZoom`.
    void pageZoom().then((found) => {
      zoom = found;
      if (live && zoom !== 1) fit();
    });
    const observer = new ResizeObserver(fit);
    for (const part of [first, last, body]) observer.observe(part);
    return () => {
      live = false;
      window.clearTimeout(shrinking);
      observer.disconnect();
    };
  }, [first, last, body]);
  return up;
}

const heightOf = (element: Element) => element.getBoundingClientRect().height;

// Scroll-linked motion for the home page.
//
// Every moment here is an enhancement over a page that is already complete:
// without script, with reduced motion, or before this runs, each section sits
// in its final state. A section asks `motion()` for GSAP and does nothing if
// it gets null back.
import { gsap } from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";

let ready = false;

/** GSAP with ScrollTrigger registered, or null when motion should stay off. */
export function motion(): { gsap: typeof gsap; ScrollTrigger: typeof ScrollTrigger } | null {
  if (matchMedia("(prefers-reduced-motion: reduce)").matches) return null;
  if (!ready) {
    gsap.registerPlugin(ScrollTrigger);
    // Fonts and the embedded app change heights after load; measure again
    // once they settle so scroll-linked sections start and end where they should.
    document.fonts?.ready.then(() => ScrollTrigger.refresh());
    addEventListener("load", () => ScrollTrigger.refresh(), { once: true });
    ready = true;
  }
  return { gsap, ScrollTrigger };
}

/** True on a mouse or trackpad, where effects can follow the pointer. */
export const finePointer = () => matchMedia("(hover: hover) and (pointer: fine)").matches;

// The assistant's window and the app beside it, the real ones, each in a
// frame, for a page that shows the one working the other. How they talk is in
// `apps/showcase/src/ask/page.ts`.
import type { Tells, Wants } from "../../../showcase/src/ask/page";

const MARK = "sajilo-ask";

/** One thing asked: `go` is the screen the app is on meanwhile, and `yes`
 * presses the button of a change. */
export interface Step {
  ask: string;
  go?: string;
  /** The screen the answer is from, which the app then goes to. */
  opens?: string;
  yes?: boolean;
}

export type Look = { theme: "light" | "dark"; accent?: string };

interface Hears {
  /** Both are up and can be asked. */
  ready?: () => void;
  /** Someone pressed or typed in one of them. */
  touched?: () => void;
  /** What the assistant's window has to say beyond that. */
  told?: (what: Tells) => void;
}

export function askWindows(assistant: HTMLIFrameElement, app: HTMLIFrameElement, hears: Hears = {}) {
  const want = (what: Wants, frame = assistant) =>
    frame.contentWindow?.postMessage({ [MARK]: what }, location.origin);
  const up = new Set<HTMLIFrameElement>();

  addEventListener("message", ({ origin, source, data }) => {
    const from = [assistant, app].find((frame) => frame.contentWindow === source);
    const what = (data as { [MARK]?: Tells } | null)?.[MARK];
    if (origin !== location.origin || !from || !what) return;
    if (what.kind === "ready") {
      up.add(from);
      if (up.size === 2) hears.ready?.();
    } else if (what.kind === "touched") hears.touched?.();
    // What one of them does, the other shows.
    else if (what.kind === "shell") want(what, from === app ? assistant : app);
    else if (from === assistant) {
      if (what.kind === "height") assistant.style.height = `${what.height}px`;
      hears.told?.(what);
    }
  });

  return {
    load({ theme }: Look) {
      for (const [frame, surface] of [[assistant, "assistant"], [app, "app"]] as const) {
        frame.src = `/assets/ask/index.html?surface=${surface}&theme=${theme}`;
      }
    },
    /** Puts back all that was asked for before, then asks this. */
    ask({ ask, go = "/" }: Step, slowly: boolean) {
      want({ kind: "afresh" });
      want({ kind: "go", route: go }, app);
      want({ kind: "ask", text: ask, slowly });
    },
    yes: () => want({ kind: "yes" }),
    /** Has the app open this screen. */
    open: (route: string) => want({ kind: "go", route }, app),
  };
}

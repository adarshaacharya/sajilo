import { isTauri } from "@tauri-apps/api/core";
import { reportError } from "./error-report";
import { api } from "./ipc";
import { isKept } from "./popover-kept";

/**
 * Opens `url` in the system's default browser. The popover is `alwaysOnTop`,
 * so it stays in front of the newly opened window unless it hides itself —
 * the link opens, it just looks like nothing happened. A popover the user
 * pinned open stays: they asked for it to.
 */
export async function openExternalLink(url: string) {
  // The showcase and ordinary browser development do not have native IPC.
  if (!isTauri()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }

  try {
    await api.openExternalUrl(url);
    if (!isKept()) await api.hidePopover().catch(() => {});
  } catch (error) {
    // Keep the popover visible when the browser hand-off fails. Previously it
    // disappeared into the tray, which made a failed Linux launcher look like
    // the article itself had opened.
    console.error("Could not open external link", error);
    reportError("link", error);
    const { message } = await import("@tauri-apps/plugin-dialog");
    // Worded for any link: a web page goes to the browser, an email address
    // to the mail app, and naming the wrong one sends people looking for the
    // wrong problem.
    await message("Could not open this link.\n\nयो लिङ्क खोल्न सकिएन।", {
      title: "Couldn’t open link / लिङ्क खुलेन",
      kind: "error",
    }).catch(() => {});
  }
}

export const PRIVACY_URL = "https://sajilo.fyi/privacy.html";
/** What the assistant is downloaded under. Links on to the privacy page. */
export const TERMS_URL = "https://sajilo.fyi/terms";
/** The page of the models behind the assistant, with whom they thank. `null`
 * until it is published: then their name leads nowhere. */
export const MODELS_URL: string | null = null;

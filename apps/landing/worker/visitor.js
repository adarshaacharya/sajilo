/**
 * Whether a download was asked for by a person, so crawlers that follow every
 * link on the page stay out of the count. They still get the file.
 *
 * Decided from headers that are read here and never kept.
 */

/** What `public/install/linux` calls itself when it fetches the file. */
const INSTALL_SCRIPT = /^sajilo-install\b/;

/** Crawlers, link previews and tools that say what they are. */
const ROBOT =
  /bot\b|bots?[/;)]|crawl|spider|slurp|preview|scan|monitor|fetch|archive|headless|lighthouse|facebookexternalhit|whatsapp|python|curl|wget|java\/|go-http|node|axios|okhttp|libwww|phantom|selenium|puppeteer|playwright/i;

/** Safari only began to send `Sec-Fetch-Mode` in 16.4. */
const OLD_SAFARI = /Version\/(?:\d|1[0-5]|16\.[0-3])(?:\.\d+)* (?:Mobile\/\S+ )?Safari\//;

export function isPerson(request) {
  if (request.method !== "GET") return false;

  const agent = request.headers.get("User-Agent") ?? "";
  if (INSTALL_SCRIPT.test(agent)) return true;
  if (!agent.startsWith("Mozilla/") || ROBOT.test(agent)) return false;

  // Loaded ahead by the browser, not clicked.
  const purpose = request.headers.get("Sec-Purpose") ?? request.headers.get("Purpose") ?? "";
  if (purpose.includes("prefetch")) return false;

  // Every current browser says that a followed link is a navigation. A script
  // that only borrows a browser's name leaves this out.
  const mode = request.headers.get("Sec-Fetch-Mode");
  return mode === null ? OLD_SAFARI.test(agent) : mode === "navigate";
}

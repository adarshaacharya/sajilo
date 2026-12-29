import {
  siApple,
  siBehance,
  siBluesky,
  siCloudflare,
  siDevdotto,
  siDiscord,
  siDribbble,
  siFacebook,
  siFigma,
  siGithub,
  siGitlab,
  siGmail,
  siGoogle,
  siGoogledocs,
  siGoogledrive,
  siGooglemaps,
  siGooglesheets,
  siInstagram,
  siMedium,
  siNetflix,
  siNotion,
  siNpm,
  siPinterest,
  siProducthunt,
  siReddit,
  siSpotify,
  siStackoverflow,
  siSubstack,
  siTelegram,
  siThreads,
  siTiktok,
  siTrello,
  siVercel,
  siViber,
  siWhatsapp,
  siWikipedia,
  siX,
  siYcombinator,
  siYoutube,
  siZoom,
} from "simple-icons";

/**
 * How a web address in a note reads: a site's mark and a short name, in
 * place of the whole `https://…`, so a note reads as writing rather than a
 * list of addresses.
 *
 * Everything here is worked out from the address alone. Nothing is fetched,
 * not a favicon and not a page title: a note stays private and works
 * offline. The marks are bundled, drawn in the text colour, for the sites
 * people link to most; any other site gets a plain link glyph.
 */

/** A site's mark: one SVG path on a 24×24 grid. */
export interface Mark {
  title: string;
  path: string;
}

export interface LinkLabel {
  /** The site's mark, or `null` for a plain link glyph. */
  mark: Mark | null;
  /** The short words shown for the address. */
  text: string;
  /** The site's name, for the list's preview line; `null` for an unknown one. */
  site: string | null;
}

interface Site {
  /** The host, or a parent of it (`google.com` matches `www.google.com`). */
  hosts: string[];
  /** When set, only addresses whose path starts like this. */
  path?: RegExp;
  mark: Mark;
  name: string;
  /** The short words for an address on this site; its name when empty. */
  label?: (url: URL, segments: string[]) => string;
}

/** The first `n` parts of the path, e.g. `owner/repo` on GitHub. */
const firstParts =
  (n: number) =>
  (_url: URL, segments: string[]): string =>
    segments.slice(0, n).join("/");

/** Path parts that name a page kind rather than an account. */
const NOT_HANDLES = new Set([
  "watch",
  "shorts",
  "embed",
  "playlist",
  "results",
  "feed",
  "channel",
  "c",
  "status",
  "p",
  "reel",
  "reels",
  "video",
  "posts",
  "groups",
  "pages",
  "events",
  "search",
  "explore",
  "hashtag",
  "share",
]);

/** The account an address is on: `@name`, or `r/name` on Reddit. Empty for
 * a video or post page, which reads best as the site's name. */
function handle(url: URL, segments: string[]): string {
  const [first = "", second = ""] = segments;
  if (url.hostname.endsWith("youtu.be")) return "";
  if ((first === "r" || first === "u") && second) return `${first}/${second}`;
  if (first.startsWith("@")) return first;
  if (!first || first.includes(".") || NOT_HANDLES.has(first)) return "";
  return `@${first}`;
}

const query = (key: string) => (url: URL) => url.searchParams.get(key) ?? "";

/** Most specific first: Google's own apps before Google itself. */
const SITES: Site[] = [
  {
    hosts: ["docs.google.com"],
    path: /^\/spreadsheets/,
    mark: siGooglesheets,
    name: "Google Sheets",
  },
  { hosts: ["docs.google.com"], mark: siGoogledocs, name: "Google Docs" },
  { hosts: ["drive.google.com"], mark: siGoogledrive, name: "Google Drive" },
  { hosts: ["mail.google.com"], mark: siGmail, name: "Gmail" },
  { hosts: ["maps.google.com", "maps.app.goo.gl"], mark: siGooglemaps, name: "Maps" },
  { hosts: ["google.com"], path: /^\/maps/, mark: siGooglemaps, name: "Maps" },
  { hosts: ["google.com"], mark: siGoogle, name: "Google", label: query("q") },
  { hosts: ["github.com"], mark: siGithub, name: "GitHub", label: firstParts(2) },
  { hosts: ["gitlab.com"], mark: siGitlab, name: "GitLab", label: firstParts(2) },
  { hosts: ["youtube.com", "youtu.be"], mark: siYoutube, name: "YouTube", label: handle },
  { hosts: ["x.com", "twitter.com"], mark: siX, name: "X", label: handle },
  { hosts: ["facebook.com", "fb.com"], mark: siFacebook, name: "Facebook", label: handle },
  { hosts: ["instagram.com"], mark: siInstagram, name: "Instagram", label: handle },
  { hosts: ["threads.net", "threads.com"], mark: siThreads, name: "Threads", label: handle },
  { hosts: ["tiktok.com"], mark: siTiktok, name: "TikTok", label: handle },
  { hosts: ["bsky.app"], mark: siBluesky, name: "Bluesky", label: firstParts(2) },
  { hosts: ["reddit.com"], mark: siReddit, name: "Reddit", label: handle },
  { hosts: ["pinterest.com"], mark: siPinterest, name: "Pinterest" },
  { hosts: ["figma.com"], mark: siFigma, name: "Figma" },
  { hosts: ["notion.so", "notion.site"], mark: siNotion, name: "Notion" },
  { hosts: ["trello.com"], mark: siTrello, name: "Trello" },
  { hosts: ["zoom.us"], mark: siZoom, name: "Zoom" },
  { hosts: ["discord.com", "discord.gg"], mark: siDiscord, name: "Discord" },
  { hosts: ["wa.me", "whatsapp.com"], mark: siWhatsapp, name: "WhatsApp" },
  { hosts: ["t.me", "telegram.org"], mark: siTelegram, name: "Telegram", label: handle },
  { hosts: ["viber.com"], mark: siViber, name: "Viber" },
  { hosts: ["wikipedia.org"], mark: siWikipedia, name: "Wikipedia", label: wikiTitle },
  { hosts: ["stackoverflow.com"], mark: siStackoverflow, name: "Stack Overflow" },
  { hosts: ["medium.com"], mark: siMedium, name: "Medium", label: handle },
  { hosts: ["substack.com"], mark: siSubstack, name: "Substack" },
  { hosts: ["dev.to"], mark: siDevdotto, name: "DEV", label: handle },
  { hosts: ["npmjs.com"], mark: siNpm, name: "npm", label: npmPackage },
  { hosts: ["vercel.com", "vercel.app"], mark: siVercel, name: "Vercel" },
  { hosts: ["cloudflare.com"], mark: siCloudflare, name: "Cloudflare" },
  { hosts: ["news.ycombinator.com"], mark: siYcombinator, name: "Hacker News" },
  { hosts: ["producthunt.com"], mark: siProducthunt, name: "Product Hunt", label: firstParts(2) },
  { hosts: ["dribbble.com"], mark: siDribbble, name: "Dribbble", label: handle },
  { hosts: ["behance.net"], mark: siBehance, name: "Behance", label: handle },
  { hosts: ["spotify.com"], mark: siSpotify, name: "Spotify" },
  { hosts: ["netflix.com"], mark: siNetflix, name: "Netflix" },
  { hosts: ["apple.com"], mark: siApple, name: "Apple" },
];

function wikiTitle(_url: URL, segments: string[]): string {
  return segments[0] === "wiki" ? (segments[1] ?? "").replace(/_/g, " ") : "";
}

function npmPackage(_url: URL, segments: string[]): string {
  if (segments[0] !== "package") return "";
  return segments.slice(1, segments[1]?.startsWith("@") ? 3 : 2).join("/");
}

/** Longest short label, in characters. */
const MAX_LABEL = 48;

function clip(text: string): string {
  return text.length > MAX_LABEL ? `${text.slice(0, MAX_LABEL - 1)}…` : text;
}

/** Characters that can't be seen but change how text reads: controls,
 * zero-width ones and those that flip the writing direction. */
const HIDDEN = /[\p{Cc}\u061c\u200b\u200e\u200f\u202a-\u202e\u2060-\u2064\u2066-\u2069\ufeff]/u;

/** `text` with its `%…` codes read as letters, unless that would bring out a
 * hidden character: one address must not be able to pass for another. */
function readable(text: string, read: (text: string) => string): string {
  try {
    const plain = read(text);
    return HIDDEN.test(plain) ? text : plain;
  } catch {
    return text;
  }
}

function decode(part: string): string {
  return readable(part, decodeURIComponent);
}

/** An address as people say it: no `https://`, no `www.`, no trailing `/`,
 * and Nepali in it read as Nepali rather than as `%E0%A4…`. A name before
 * an `@` is left out: `https://bank.com@example.net/` leads to example.net,
 * and should say so. */
export function bareAddress(address: string): string {
  const short = address
    .replace(/^https?:[\\/]*/i, "")
    .replace(/^[^\\/?#]*@/, "")
    .replace(/^www\./i, "")
    .replace(/\/$/, "");
  return readable(short, decodeURI);
}

function matches(host: string, site: string): boolean {
  return host === site || host.endsWith(`.${site}`);
}

/** The mark and short words for a web address, or `null` for text that
 * isn't one. */
export function linkLabel(address: string): LinkLabel | null {
  if (/^mailto:/i.test(address)) {
    const to = decode(address.slice(7).split("?")[0] ?? "");
    return to ? { mark: null, text: clip(to), site: null } : null;
  }
  let url: URL;
  try {
    url = new URL(address);
  } catch {
    return null;
  }
  if (url.protocol !== "http:" && url.protocol !== "https:") return null;
  const host = url.hostname.replace(/^(www|m|mobile)\./, "");
  const segments = url.pathname.split("/").filter(Boolean).map(decode);
  const site = SITES.find(
    (one) =>
      one.hosts.some((name) => matches(host, name)) && (!one.path || one.path.test(url.pathname)),
  );
  if (site) {
    const words = site.label?.(url, segments).trim() ?? "";
    return { mark: site.mark, text: clip(words || site.name), site: site.name };
  }
  const first = segments[0];
  const more = segments.length > 1 ? "/…" : "";
  return { mark: null, text: clip(first ? `${host}/${first}${more}` : host), site: null };
}

const ADDRESS = /(https?:\/\/|mailto:)[^\s<>"')\]]+/gi;

/** A line of plain text with each web address in it written short, for the
 * list's preview: `GitHub · owner/repo` rather than the whole address. */
export function shortenLinks(text: string): string {
  return text.replace(ADDRESS, (address) => {
    const label = linkLabel(address);
    if (!label) return address;
    return label.site && label.text !== label.site ? `${label.site} · ${label.text}` : label.text;
  });
}

const SVG = "http://www.w3.org/2000/svg";

/** A site's mark, or the plain link glyph, as an SVG element in the text
 * colour. */
export function markElement(mark: Mark | null): SVGSVGElement {
  const svg = document.createElementNS(SVG, "svg");
  svg.setAttribute("viewBox", "0 0 24 24");
  svg.setAttribute("aria-hidden", "true");
  svg.setAttribute("class", "cm-note-chip__mark");
  const path = document.createElementNS(SVG, "path");
  if (mark) {
    path.setAttribute("d", mark.path);
    path.setAttribute("fill", "currentColor");
  } else {
    // Two links of a chain, drawn in strokes to match the SF link glyph.
    path.setAttribute(
      "d",
      "M10 14a4.5 4.5 0 0 0 6.4 0l3-3a4.5 4.5 0 0 0-6.4-6.4l-1.2 1.2M14 10a4.5 4.5 0 0 0-6.4 0l-3 3a4.5 4.5 0 0 0 6.4 6.4l1.2-1.2",
    );
    path.setAttribute("fill", "none");
    path.setAttribute("stroke", "currentColor");
    path.setAttribute("stroke-width", "2.2");
    path.setAttribute("stroke-linecap", "round");
  }
  svg.append(path);
  return svg;
}

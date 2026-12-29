import { expect, test } from "bun:test";
import { isPerson } from "./visitor.js";

const ask = (agent, headers = {}, method = "GET") =>
  isPerson(new Request("https://sajilo.fyi/dl/windows", { method, headers: { "User-Agent": agent, ...headers } }));

const CHROME = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/143.0.0.0 Safari/537.36";
const FIREFOX = "Mozilla/5.0 (X11; Linux x86_64; rv:146.0) Gecko/20100101 Firefox/146.0";
const safari = (version) =>
  `Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/${version} Safari/605.1.15`;
const clicked = { "Sec-Fetch-Mode": "navigate" };

test("counts a link followed in a browser", () => {
  for (const agent of [CHROME, FIREFOX, safari("26.1")]) expect(ask(agent, clicked)).toBe(true);
});

test("counts Safari from before it sent Sec-Fetch-Mode", () => {
  expect(ask(safari("15.6.1"))).toBe(true);
  expect(ask(safari("16.3"))).toBe(true);
  expect(ask(safari("16.4"))).toBe(false);
  expect(ask(safari("26.1"))).toBe(false);
});

test("counts the Linux install script", () => {
  expect(ask("sajilo-install")).toBe(true);
});

test("leaves out robots, named or not", () => {
  for (const agent of [
    "Mozilla/5.0 (compatible; Googlebot/2.1; +http://www.google.com/bot.html)",
    "Mozilla/5.0 AppleWebKit/537.36 (KHTML, like Gecko; compatible; GPTBot/1.2; +https://openai.com/gptbot)",
    "Mozilla/5.0 (compatible; AhrefsBot/7.0; +http://ahrefs.com/robot/)",
    "facebookexternalhit/1.1",
    "curl/8.7.1",
    "python-requests/2.32",
    "",
    CHROME.replace("Chrome", "HeadlessChrome"),
  ]) {
    expect(ask(agent)).toBe(false);
    expect(ask(agent, clicked)).toBe(false);
  }
  // A borrowed browser name.
  expect(ask(CHROME)).toBe(false);
});

test("leaves out prefetches, page scripts and HEAD", () => {
  expect(ask(CHROME, { ...clicked, "Sec-Purpose": "prefetch" })).toBe(false);
  expect(ask(CHROME, { "Sec-Fetch-Mode": "cors" })).toBe(false);
  expect(ask(CHROME, clicked, "HEAD")).toBe(false);
});

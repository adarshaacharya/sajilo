// Renders a page of src/pages/og/ to public/assets/ at 1200×630, from the
// production build so no dev toolbar ends up in the picture: `bun run og` the
// site's own card, `bun run og assistant` that of /assistant.
//
// The file is named by its contents because Twitter and others keep an image by
// its address: a new picture under the old name goes on showing the old one.
// Afterwards, point the card in src/lib/seo.ts at the new file. Older ones
// stay, since posts already shared still load them.
import { spawn, spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const CHROME = process.env.CHROME ?? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const SITE_PORT = 4399;
const DEBUG_PORT = 9399;
/** The app's screens fade in once their data is read; let them finish. */
const SETTLE_MS = 5000;

const card = process.argv[2];
const page = card ? `og/${card}` : "og";

const root = join(import.meta.dirname, "..");
const profile = mkdtempSync(join(tmpdir(), "sajilo-og-"));
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

async function answers(url) {
  for (let i = 0; i < 60; i++) {
    try {
      if ((await fetch(url)).ok) return;
    } catch {}
    await sleep(250);
  }
  throw new Error(`${url} never answered`);
}

if (spawnSync("bun", ["run", "build"], { cwd: root, stdio: "ignore" }).status !== 0) {
  throw new Error("the build failed; run `bun run build` to see why");
}

const site = spawn("bunx", ["astro", "preview", "--port", String(SITE_PORT)], { cwd: root, stdio: "ignore" });
const chrome = spawn(
  CHROME,
  ["--headless=new", "--hide-scrollbars", "--no-first-run", `--remote-debugging-port=${DEBUG_PORT}`, `--user-data-dir=${profile}`, "about:blank"],
  { stdio: "ignore" },
);
try {
  await Promise.all([answers(`http://localhost:${SITE_PORT}/${page}`), answers(`http://127.0.0.1:${DEBUG_PORT}/json/version`)]);
  const tab = await (await fetch(`http://127.0.0.1:${DEBUG_PORT}/json/new?about:blank`, { method: "PUT" })).json();
  const socket = new WebSocket(tab.webSocketDebuggerUrl);
  await new Promise((resolve) => (socket.onopen = resolve));

  let id = 0;
  const waiting = new Map();
  socket.onmessage = (event) => {
    const message = JSON.parse(event.data);
    waiting.get(message.id)?.(message.result);
  };
  const send = (method, params) =>
    new Promise((resolve) => {
      waiting.set(++id, resolve);
      socket.send(JSON.stringify({ id, method, params }));
    });

  await send("Emulation.setDeviceMetricsOverride", { width: 1200, height: 630, deviceScaleFactor: 1, mobile: false });
  await send("Page.navigate", { url: `http://localhost:${SITE_PORT}/${page}` });
  await sleep(SETTLE_MS);
  const { data } = await send("Page.captureScreenshot", { format: "png" });
  const png = Buffer.from(data, "base64");
  const name = `${card ? `og-${card}` : "og"}-${createHash("sha256").update(png).digest("hex").slice(0, 8)}.png`;
  await Bun.write(join(root, "public/assets", name), png);
  console.log(`wrote public/assets/${name}; point its card in src/lib/seo.ts at it`);
} finally {
  const closed = new Promise((resolve) => chrome.once("exit", resolve));
  chrome.kill();
  site.kill();
  await closed;
  rmSync(profile, { recursive: true, force: true, maxRetries: 3 });
}

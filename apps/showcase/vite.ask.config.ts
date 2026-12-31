import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";

/** The assistant's window for the site's page about it, built beside the app's
 * other screens. Apart from them, so that no other page loads it; see
 * `src/ask/`. The settings that repeat are explained in `vite.config.ts`. */
const here = (path: string) => fileURLToPath(new URL(path, import.meta.url));

/** The recording the site already has is three megabytes; the window needs
 * these few answers of it. */
const samples: Plugin = {
  name: "samples",
  resolveId: (id) => (id === "virtual:samples" ? `\0${id}` : undefined),
  load(id) {
    if (id !== "\0virtual:samples") return;
    const { commands } = JSON.parse(readFileSync(here("./src/data/scenes.json"), "utf8"));
    const { get_weather, list_places, get_bazar, get_forex, get_stocks, get_nepse_intraday } = commands;
    const stocks = { ...get_stocks, value: { ...get_stocks.value } };
    for (const [name, held] of Object.entries(stocks.value)) {
      // One company is asked for, out of a few hundred.
      if (Array.isArray(held)) {
        stocks.value[name] = held.filter((each) => each?.symbol === "NABIL");
      }
    }
    return `export default ${JSON.stringify({
      get_weather,
      list_places,
      get_bazar,
      get_forex,
      get_nepse_intraday,
      get_stocks: stocks,
      get_rashifal_period: commands["get_rashifal_period:daily"],
    })}`;
  },
};

export default defineConfig({
  root: here("./src/ask"),
  base: "./",
  plugins: [samples, react(), tailwindcss()],
  resolve: {
    dedupe: ["react", "react-dom", "react-router", "swr", "motion", "sf-symbols-lib", "lightweight-charts"],
    alias: [
      { find: /^@tauri-apps\/api\/core$/, replacement: here("./src/ask/core.ts") },
      { find: /^@tauri-apps\/api\/event$/, replacement: here("./src/ask/event.ts") },
      { find: /^@tauri-apps\/api\/.*$/, replacement: here("./src/tauri-stub/noop.ts") },
      { find: /^@tauri-apps\/plugin-opener$/, replacement: here("./src/tauri-stub/opener.ts") },
      { find: /^@tauri-apps\/plugin-.*$/, replacement: here("./src/tauri-stub/noop.ts") },
    ],
  },
  // The Devanagari face is the one in ../app.
  publicDir: false,
  build: {
    target: "safari15",
    outDir: here("../landing/public/assets/ask"),
    emptyOutDir: true,
  },
  define: { __BUILD_ID__: JSON.stringify("ask") },
});

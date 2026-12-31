import { defineConfig } from "astro/config";
import { rehypeHeadingIds } from "@astrojs/markdown-remark";
import tailwindcss from "@tailwindcss/vite";
import codeBlocks from "./src/lib/code-blocks.mjs";
import foldIds from "./src/lib/fold-ids.mjs";
import headingAnchors from "./src/lib/heading-anchors.mjs";

export default defineConfig({
  site: "https://sajilo.fyi",
  output: "static",
  // `install.html` and `404.html` keep the URLs the old hand-written site had,
  // so every link already out on the web stays valid.
  build: { format: "file" },
  // A "#" after each docs heading, to link a section; see the plugin. Astro
  // gives headings their ids after user plugins run, so its own id step goes
  // first here. Folds get ids too, to be linked and searched.
  markdown: {
    rehypePlugins: [rehypeHeadingIds, headingAnchors, foldIds],
    // Both themes' colours go out as CSS variables; `layouts/Docs.astro` picks
    // one by the page's theme.
    shikiConfig: {
      themes: { light: "github-light-default", dark: "github-dark-default" },
      defaultColor: false,
      transformers: [codeBlocks()],
    },
  },
  // The recording the page reads its numbers from lives in the showcase
  // package; Vite refuses to serve files outside the project root unless told.
  vite: {
    plugins: [tailwindcss()],
    server: { fs: { allow: ["..", "../../data/config"] } },
  },
});

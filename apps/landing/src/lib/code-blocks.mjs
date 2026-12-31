/**
 * Gives every fenced code block in the docs a bar above it: what the code is on
 * the left, a copy button on the right.
 *
 * A Shiki transformer, run at build time. The name comes from the fence, as in
 * ```ini title="~/.config/polybar/config.ini"; without one, a shell command is
 * called "Terminal" and anything else by its language. The button is wired up
 * in `scripts/docs.ts`.
 */
const el = (tagName, properties, children = []) => ({ type: "element", tagName, properties, children });

const icon = (name, ...paths) =>
  el(
    "svg",
    { class: `icon-${name}`, viewBox: "0 0 16 16", "aria-hidden": "true" },
    paths.map((d) => el("path", { d })),
  );

/** Shared with the page's own copy button, `components/docs/CopyPage.astro`. */
export const COPY_ICON = ["M6.5 5h6A1.5 1.5 0 0 1 14 6.5v6a1.5 1.5 0 0 1-1.5 1.5h-6A1.5 1.5 0 0 1 5 12.5v-6A1.5 1.5 0 0 1 6.5 5Z", "M11 5V3.5A1.5 1.5 0 0 0 9.5 2h-6A1.5 1.5 0 0 0 2 3.5v6A1.5 1.5 0 0 0 3.5 11H5"];
export const DONE_ICON = ["m3 8.5 3.2 3.2L13 5"];

const TERMINAL_ICON = ["m4 5 3 3-3 3", "M8.5 11.5H12"];
const FILE_ICON = ["M9 2H4.5A1.5 1.5 0 0 0 3 3.5v9A1.5 1.5 0 0 0 4.5 14h7a1.5 1.5 0 0 0 1.5-1.5V6L9 2Z", "M9 2v4h4"];

const SHELLS = new Set(["bash", "sh", "shell", "zsh"]);

export default function codeBlocks() {
  return {
    name: "sajilo:code-blocks",
    root(root) {
      const { lang, meta } = this.options;
      const named = meta?.__raw?.match(/title="([^"]+)"/)?.[1];
      const terminal = !named && SHELLS.has(lang);
      root.children = [
        el("div", { class: "code" }, [
          el("div", { class: "code-bar" }, [
            terminal ? icon("kind", ...TERMINAL_ICON) : icon("kind", ...FILE_ICON),
            el("span", { class: "code-title" }, [{ type: "text", value: named ?? (terminal ? "Terminal" : lang) }]),
            el("button", { type: "button", class: "copy", "data-copy-code": "", "aria-label": "Copy code" }, [
              icon("copy", ...COPY_ICON),
              icon("done", ...DONE_ICON),
            ]),
          ]),
          ...root.children,
        ]),
      ];
    },
  };
}

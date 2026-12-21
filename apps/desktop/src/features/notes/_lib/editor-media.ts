import { type EditorView, WidgetType } from "@codemirror/view";
import { type LinkLabel, linkLabel, type Mark, markElement } from "./link-label";

/**
 * Pictures and web links in a note. A pasted or dropped image is kept by the
 * app and written into the note as `![](sajilo-image:<id>)`; a link to the
 * web is plain Markdown, `[words](https://…)` or the address on its own.
 */

/** How a note refers to an image Sajilo keeps; matches `IMAGE_PREFIX` in
 * the shell's `notes.rs`. */
export const IMAGE_SCHEME = "sajilo-image:";

/** A web address on its own, as typed or pasted. */
const LONE_URL = /^(https?:\/\/|mailto:)[^\s<>"']+$/i;

export function isUrl(text: string): boolean {
  return LONE_URL.test(text.trim());
}

/** Turns an image reference into something an `<img>` can show: a kept
 * image's bytes as an object URL, or a web image as it is. */
export type ImageLoader = (src: string) => Promise<string>;

export class ImageWidget extends WidgetType {
  constructor(
    readonly src: string,
    readonly alt: string,
    readonly load: ImageLoader,
    /** Shown under the Markdown being edited, rather than in its place. */
    readonly below: boolean,
  ) {
    super();
  }
  eq(other: ImageWidget) {
    return other.src === this.src && other.alt === this.alt && other.below === this.below;
  }
  toDOM(view: EditorView) {
    const frame = document.createElement("span");
    frame.className = `cm-note-image${this.below ? " is-below" : ""}`;
    const image = document.createElement("img");
    image.alt = this.alt;
    image.draggable = false;
    image.decoding = "async";
    image.addEventListener("load", () => view.requestMeasure());
    image.addEventListener("error", () => frame.classList.add("is-missing"));
    this.load(this.src)
      .then((url) => {
        image.src = url;
      })
      .catch(() => frame.classList.add("is-missing"));
    frame.append(image);
    return frame;
  }
  get estimatedHeight() {
    return 160;
  }
  ignoreEvent() {
    return false;
  }
}

/**
 * A bare web address, drawn as a chip: the site's mark and a short name
 * (`GitHub  owner/repo`). Clicking it opens the address; the address itself
 * comes back, to edit, as soon as the cursor is on its line.
 */
export class LinkChipWidget extends WidgetType {
  readonly label: LinkLabel;
  constructor(
    readonly address: string,
    readonly open: (url: string) => void,
  ) {
    super();
    this.label = linkLabel(address) ?? { mark: null, text: address, site: null };
  }
  eq(other: LinkChipWidget) {
    return other.address === this.address;
  }
  toDOM() {
    const chip = document.createElement("span");
    chip.className = "cm-note-chip";
    chip.title = this.address;
    chip.setAttribute("role", "link");
    const text = document.createElement("span");
    text.className = "cm-note-chip__text";
    text.textContent = this.label.text;
    chip.append(markElement(this.label.mark), text);
    chip.addEventListener("mousedown", (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      this.open(this.address);
    });
    return chip;
  }
  ignoreEvent() {
    return true;
  }
}

/**
 * A site's mark in front of a `[words](url)` link, in place of its `[`, or a
 * plain link glyph for a site without one: the words stay the user's own,
 * the mark says where they lead.
 */
export class LinkMarkWidget extends WidgetType {
  constructor(
    readonly address: string,
    readonly mark: Mark | null,
    readonly open: (url: string) => void,
  ) {
    super();
  }
  eq(other: LinkMarkWidget) {
    return other.address === this.address;
  }
  toDOM() {
    const frame = document.createElement("span");
    frame.className = "cm-note-link-mark";
    frame.append(markElement(this.mark));
    frame.addEventListener("mousedown", (event) => {
      if (event.button !== 0) return;
      event.preventDefault();
      this.open(this.address);
    });
    return frame;
  }
  ignoreEvent() {
    return true;
  }
}

/** The web address under `pos` on its line, from `[words](url)` or a bare
 * address, if there is one. */
export function urlAt(lineText: string, lineFrom: number, pos: number): string | null {
  const offset = pos - lineFrom;
  for (const match of lineText.matchAll(/!?\[([^\]\n]*)\]\(([^)\s]+)\)/g)) {
    const start = match.index ?? 0;
    if (offset >= start && offset <= start + match[0].length && !match[0].startsWith("!")) {
      return match[2] ?? null;
    }
  }
  for (const match of lineText.matchAll(/(https?:\/\/|mailto:)[^\s<>"')\]]+/gi)) {
    const start = match.index ?? 0;
    if (offset >= start && offset <= start + match[0].length) return match[0];
  }
  return null;
}

/** Image files on a paste or a drop, in order. */
export function imageFiles(data: DataTransfer | null): File[] {
  return Array.from(data?.items ?? [])
    .filter((item) => item.kind === "file" && item.type.startsWith("image/"))
    .map((item) => item.getAsFile())
    .filter((file): file is File => file !== null);
}

/** Markdown for kept images, one per line. */
export function imageMarkdown(ids: string[]): string {
  return ids.map((id) => `![](${IMAGE_SCHEME}${id})`).join("\n");
}

import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { markdown, markdownLanguage } from "@codemirror/lang-markdown";
import { HighlightStyle, syntaxHighlighting, syntaxTree } from "@codemirror/language";
import { languages } from "@codemirror/language-data";
import { highlightSelectionMatches, search, searchKeymap } from "@codemirror/search";
import {
  Annotation,
  type ChangeSet,
  EditorState,
  type Extension,
  Prec,
  RangeSetBuilder,
  StateEffect,
  StateField,
} from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  keymap,
  placeholder as placeholderExt,
  ViewPlugin,
  type ViewUpdate,
  WidgetType,
} from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { GFM } from "@lezer/markdown";
import { formatKeymap } from "./editor-format";
import {
  type ImageLoader,
  ImageWidget,
  imageFiles,
  isUrl,
  LinkChipWidget,
  LinkMarkWidget,
  urlAt,
} from "./editor-media";
import { type SlashCommand, slashMenu } from "./editor-slash";
import { clickBelowTable, tableField } from "./editor-table";
import { linkLabel } from "./link-label";

/**
 * The Notes editor: Markdown that reads as formatted text.
 *
 * The note is kept as the Markdown the user typed (CodeMirror edits plain
 * text, which is also what keeps Devanagari input dependable), and the
 * syntax is hidden everywhere except the line being edited: a heading's
 * `#`, `**` around bold. List bullets and checklist boxes are drawn even on
 * the line being typed, the moment `- ` or `[] ` is typed, and the cursor
 * steps over them as one character.
 * Nobody has to learn Markdown: `[]` and a space starts a checklist, Enter
 * carries a list or checklist on, and the format bar does the rest.
 */

/** Ticks or unticks the checklist box at `pos` (the `[` of `[ ]`). */
function toggleTask(view: EditorView, pos: number) {
  const mark = view.state.sliceDoc(pos + 1, pos + 2);
  view.dispatch({ changes: { from: pos + 1, to: pos + 2, insert: mark === " " ? "x" : " " } });
}

class CheckboxWidget extends WidgetType {
  constructor(
    readonly checked: boolean,
    readonly pos: number,
  ) {
    super();
  }
  eq(other: CheckboxWidget) {
    return other.checked === this.checked && other.pos === this.pos;
  }
  toDOM(view: EditorView) {
    const box = document.createElement("input");
    box.type = "checkbox";
    box.checked = this.checked;
    box.className = "cm-note-check";
    box.setAttribute("aria-label", this.checked ? "Ticked" : "Not ticked");
    box.addEventListener("mousedown", (event) => {
      event.preventDefault();
      toggleTask(view, this.pos);
    });
    return box;
  }
  ignoreEvent() {
    return false;
  }
}

class BulletWidget extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const dot = document.createElement("span");
    dot.className = "cm-note-bullet";
    dot.textContent = "•";
    return dot;
  }
}

class RuleWidget extends WidgetType {
  eq() {
    return true;
  }
  toDOM() {
    const rule = document.createElement("span");
    rule.className = "cm-note-rule";
    return rule;
  }
}

const hide = Decoration.replace({});
const rule = Decoration.replace({ widget: new RuleWidget() });
const INLINE_CODE = Decoration.mark({ class: "cm-note-inline-code" });
const bullet = Decoration.replace({ widget: new BulletWidget() });
const lineClass = (name: string) => Decoration.line({ class: name });
const HEADING_LINE: Record<string, Decoration> = {
  ATXHeading1: lineClass("cm-note-h1"),
  ATXHeading2: lineClass("cm-note-h2"),
  ATXHeading3: lineClass("cm-note-h3"),
  ATXHeading4: lineClass("cm-note-h3"),
};
const TITLE_LINE = lineClass("cm-note-title");
const CODE_LINE = lineClass("cm-note-code");
const CODE_FIRST = lineClass("cm-note-code cm-note-code-first");
const CODE_LAST = lineClass("cm-note-code cm-note-code-last");
const CODE_ONLY = lineClass("cm-note-code cm-note-code-first cm-note-code-last");
const QUOTE_LINE = lineClass("cm-note-quote");
const DONE_LINE = lineClass("cm-note-done");

/** A list line whose wrapped lines hang under its text, not under its bullet:
 * the indent is the leading spaces plus the marker, set in CSS. */
function listLine(kind: "bullet" | "task", lead: number): Decoration {
  return Decoration.line({
    class: `cm-note-li cm-note-li-${kind}`,
    attributes: { style: `--li-lead: ${lead}` },
  });
}
const LINK = Decoration.mark({ class: "cm-note-link" });
const URL_MARK = Decoration.mark({ class: "cm-note-url" });
const TAG = Decoration.mark({ class: "cm-note-tag" });
const DUE = Decoration.mark({ class: "cm-note-due" });

/** Lines holding the cursor or a selection: their Markdown stays visible. */
function activeLines(state: EditorState): Set<number> {
  const lines = new Set<number>();
  for (const range of state.selection.ranges) {
    const first = state.doc.lineAt(range.from).number;
    const last = state.doc.lineAt(range.to).number;
    for (let line = first; line <= last; line++) lines.add(line);
  }
  return lines;
}

const WIKILINK = /\[\[[^\]\n]+\]\]/g;
/** An `@date` in the form a note keeps one (`@Poush 8`, `@पुष ८, २०८३`,
 * `@2083-09-08`), to draw. Which day it is, and whether it is one, is the
 * shell's to say; this only finds the shape. */
const DUE_DATE =
  /(^|\s)(@(?:[\p{L}\p{M}]+ [0-9०-९]{1,2}(?:,? [0-9०-९]{4})?|[0-9०-९]{4}-[0-9०-९]{1,2}-[0-9०-९]{1,2}))(?![\p{L}\p{N}])/gu;
/** A word after an `@`, just finished: maybe a day's words to turn into a
 * date. */
const AT_WORD_END = /(^|\s)@([\p{L}\p{M}]+)$/u;
const HASHTAG = /(^|\s)(#[\p{L}\p{M}\p{N}_/-]*\p{L}[\p{L}\p{M}\p{N}_/-]*)/gu;

/** What `decorate` draws, and the drawn markers the cursor treats as one
 * character: a bullet or a box, never half of one. */
interface Drawn {
  decorations: DecorationSet;
  atomic: DecorationSet;
}

function decorate(view: EditorView, loadImage: ImageLoader, openUrl: (url: string) => void): Drawn {
  const { state } = view;
  const atomic = new RangeSetBuilder<Decoration>();
  const markers: { from: number; to: number }[] = [];
  const active = activeLines(state);
  // Collected unsorted, then sorted: line decorations, replaces and marks
  // from separate passes interleave.
  const found: { from: number; to: number; deco: Decoration }[] = [];
  const add = (from: number, to: number, deco: Decoration) => found.push({ from, to, deco });

  // The first line is the title, as in Apple Notes.
  if (state.doc.lines > 0 && state.doc.line(1).length > 0) add(0, 0, TITLE_LINE);

  for (const { from, to } of view.visibleRanges) {
    syntaxTree(state).iterate({
      from,
      to,
      enter: (node) => {
        const line = state.doc.lineAt(node.from);
        const editing = active.has(line.number);
        const heading = HEADING_LINE[node.name];
        if (heading) add(line.from, line.from, heading);
        switch (node.name) {
          case "FencedCode":
          case "CodeBlock": {
            // A box around the whole block, its first and last line rounded.
            const first = line.number;
            const last = state.doc.lineAt(node.to).number;
            for (let n = first; n <= last; n++) {
              const deco =
                first === last
                  ? CODE_ONLY
                  : n === first
                    ? CODE_FIRST
                    : n === last
                      ? CODE_LAST
                      : CODE_LINE;
              add(state.doc.line(n).from, state.doc.line(n).from, deco);
            }
            break;
          }
          case "CodeInfo":
            if (!editing) add(node.from, node.to, hide);
            break;
          case "InlineCode":
            add(node.from, node.to, INLINE_CODE);
            break;
          case "Blockquote": {
            const last = state.doc.lineAt(node.to).number;
            for (let n = line.number; n <= last; n++) {
              add(state.doc.line(n).from, state.doc.line(n).from, QUOTE_LINE);
            }
            break;
          }
          case "QuoteMark":
            if (!editing) add(node.from, Math.min(node.to + 1, line.to), hide);
            break;
          case "HorizontalRule":
            if (!editing) add(node.from, node.to, rule);
            break;
          case "HeaderMark":
            if (!editing) add(node.from, Math.min(node.to + 1, line.to), hide);
            break;
          case "EmphasisMark":
          case "StrikethroughMark":
          case "CodeMark":
            if (!editing) add(node.from, node.to, hide);
            break;
          case "TaskMarker": {
            const checked = /x/i.test(state.sliceDoc(node.from, node.to));
            if (checked) add(line.from, line.from, DONE_LINE);
            // The box replaces the list's `- ` in front of it too.
            const listMark = state.sliceDoc(line.from, node.from);
            const lead = listMark.search(/\S/);
            const start = line.from + lead;
            add(
              start,
              node.to,
              Decoration.replace({ widget: new CheckboxWidget(checked, node.from) }),
            );
            markers.push({ from: start, to: node.to });
            add(line.from, line.from, listLine("task", lead));
            break;
          }
          case "Image": {
            // `![words](src)`: the picture, in place of the Markdown; while
            // its line is being edited, the Markdown with the picture below.
            const text = state.sliceDoc(node.from, node.to);
            const parts = /^!\[([^\]]*)\]\(([^)\s]+)/.exec(text);
            if (!parts) break;
            const widget = (below: boolean) =>
              new ImageWidget(parts[2] ?? "", parts[1] ?? "", loadImage, below);
            if (editing)
              add(node.to, node.to, Decoration.widget({ widget: widget(true), side: 1 }));
            else add(node.from, node.to, Decoration.replace({ widget: widget(false) }));
            return false;
          }
          case "Link": {
            // `[words](https://…)`: the words, as a link; the rest hidden
            // until the line is edited.
            const text = state.sliceDoc(node.from, node.to);
            const close = text.indexOf("](");
            if (!text.startsWith("[") || close < 0) break;
            add(node.from, node.to, URL_MARK);
            if (!editing) {
              // The site's mark, or a plain link glyph, takes the `[`'s place.
              const address = /^\]\(([^)\s]+)/.exec(text.slice(close))?.[1] ?? "";
              const label = linkLabel(address);
              const lead = label
                ? Decoration.replace({ widget: new LinkMarkWidget(address, label.mark, openUrl) })
                : hide;
              add(node.from, node.from + 1, lead);
              add(node.from + close, node.to, hide);
            }
            return false;
          }
          case "URL": {
            // An address on its own (GFM's autolink): a chip with the
            // site's mark and a short name, and the address itself while
            // its line is being edited.
            const address = state.sliceDoc(node.from, node.to);
            if (!editing && linkLabel(address)) {
              const chip = new LinkChipWidget(address, openUrl);
              add(node.from, node.to, Decoration.replace({ widget: chip }));
            } else add(node.from, node.to, URL_MARK);
            break;
          }
          case "ListMark": {
            const after = state.sliceDoc(node.to, node.to + 4);
            const isTask = /^ \[[ xX]\]/.test(after);
            const ordered = /\d/.test(state.sliceDoc(node.from, node.to));
            // A list item's first line only: a mark is where the item starts.
            if (!isTask && !ordered && node.from >= line.from) {
              add(node.from, node.to, bullet);
              markers.push({ from: node.from, to: node.to });
              add(line.from, line.from, listLine("bullet", node.from - line.from));
            }
            break;
          }
        }
      },
    });

    // A `- ` just typed under a paragraph: Markdown doesn't let an empty
    // item start a list there, so it isn't one until text follows. On the
    // line being typed it's drawn as the bullet it's about to be.
    for (const number of active) {
      const line = state.doc.line(number);
      if (line.from < from || line.to > to) continue;
      const empty = /^(\s*)[-*+] $/.exec(line.text);
      if (!empty) continue;
      const at = line.from + (empty[1] ?? "").length;
      if (markers.some((marker) => marker.from === at)) continue;
      add(at, at + 1, bullet);
      markers.push({ from: at, to: at + 1 });
      add(line.from, line.from, listLine("bullet", at - line.from));
    }

    // [[Links]] and #tags aren't part of Markdown's syntax tree.
    const text = state.sliceDoc(from, to);
    for (const match of text.matchAll(WIKILINK)) {
      const start = from + (match.index ?? 0);
      add(start, start + match[0].length, LINK);
      if (!active.has(state.doc.lineAt(start).number)) {
        add(start, start + 2, hide);
        add(start + match[0].length - 2, start + match[0].length, hide);
      }
    }
    for (const match of text.matchAll(DUE_DATE)) {
      const start = from + (match.index ?? 0) + (match[1] ?? "").length;
      add(start, start + (match[2] ?? "").length, DUE);
    }
    for (const match of text.matchAll(HASHTAG)) {
      const lead = match[1] ?? "";
      const tag = match[2] ?? "";
      const start = from + (match.index ?? 0) + lead.length;
      const line = state.doc.lineAt(start);
      // A heading's `# ` isn't a tag.
      if (start === line.from && /^#+\s/.test(line.text)) continue;
      add(start, start + tag.length, TAG);
    }
  }

  found.sort(
    (a, b) => a.from - b.from || (a.deco.startSide ?? 0) - (b.deco.startSide ?? 0) || a.to - b.to,
  );
  const builder = new RangeSetBuilder<Decoration>();
  let lastEnd = -1;
  for (const { from, to, deco } of found) {
    // Replacements may not overlap; the first wins.
    const replaces = from !== to && (deco.spec.widget || deco === hide || deco === rule);
    if (replaces && from < lastEnd) continue;
    builder.add(from, to, deco);
    if (replaces) lastEnd = to;
  }
  markers.sort((a, b) => a.from - b.from);
  for (const { from, to } of markers) atomic.add(from, to, hide);
  return { decorations: builder.finish(), atomic: atomic.finish() };
}

function livePreview(loadImage: ImageLoader, openUrl: (url: string) => void) {
  return ViewPlugin.fromClass(
    class {
      drawn: Drawn;
      constructor(view: EditorView) {
        this.drawn = decorate(view, loadImage, openUrl);
      }
      update(update: ViewUpdate) {
        // On a slow computer the Markdown is still being read when the note
        // first draws, so draw again once more of it has been.
        const read = syntaxTree(update.startState) !== syntaxTree(update.state);
        if (update.docChanged || update.selectionSet || update.viewportChanged || read) {
          this.drawn = decorate(update.view, loadImage, openUrl);
        }
      }
    },
    {
      decorations: (plugin) => plugin.drawn.decorations,
      // Arrow keys and Backspace take a bullet or a box as one character.
      provide: (plugin) =>
        EditorView.atomicRanges.of((view) => view.plugin(plugin)?.drawn.atomic ?? Decoration.none),
    },
  );
}

/** `[]` or `[ ]` and a space at a line's start becomes a checklist item. */
const checklistShortcut = EditorView.inputHandler.of((view, from, to, text) => {
  if (text !== " ") return false;
  const line = view.state.doc.lineAt(from);
  const before = view.state.sliceDoc(line.from, from);
  const match = /^(\s*)\[ ?\]$/.exec(before);
  if (!match) return false;
  const indent = match[1] ?? "";
  view.dispatch({
    changes: { from: line.from, to, insert: `${indent}- [ ] ` },
    selection: { anchor: line.from + indent.length + 6 },
  });
  return true;
});

/**
 * Backspace just after a bullet or a box takes the whole marker away and
 * keeps the line's text, as in Apple Notes: never a stray `-` or `[ ]` left
 * behind as plain text.
 */
const removeMarker = Prec.highest(
  keymap.of([
    {
      key: "Backspace",
      run: (view) => {
        const { main } = view.state.selection;
        if (!main.empty) return false;
        const line = view.state.doc.lineAt(main.head);
        const before = view.state.sliceDoc(line.from, main.head);
        const marker = /^(\s*)[-*+] (\[[ xX]\] )?$/.exec(before);
        if (!marker) return false;
        const start = line.from + (marker[1] ?? "").length;
        view.dispatch({
          changes: { from: start, to: main.head },
          selection: { anchor: start },
          userEvent: "delete.backward",
        });
        return true;
      },
    },
  ]),
);

/** Opens a `[[link]]` on click, by the note it names, and a web link in the
 * browser. */
function linkClicks(onLink: (title: string) => void, openUrl: (url: string) => void) {
  return EditorView.domEventHandlers({
    mousedown(event, view) {
      const target = event.target as HTMLElement | null;
      if (target?.closest(".cm-note-url")) {
        const pos = view.posAtCoords({ x: event.clientX, y: event.clientY });
        if (pos === null) return false;
        const line = view.state.doc.lineAt(pos);
        const url = urlAt(line.text, line.from, pos);
        if (!url) return false;
        event.preventDefault();
        openUrl(url);
        return true;
      }
      if (!target?.closest(".cm-note-link")) return false;
      const pos = view.posAtCoords({ x: event.clientX, y: event.clientY });
      if (pos === null) return false;
      const line = view.state.doc.lineAt(pos);
      for (const match of line.text.matchAll(WIKILINK)) {
        const start = line.from + (match.index ?? 0);
        if (pos >= start && pos <= start + match[0].length) {
          const title = (match[0].slice(2, -2).split(/[|#]/)[0] ?? "").trim();
          if (!title) return false;
          event.preventDefault();
          onLink(title);
          return true;
        }
      }
      return false;
    },
  });
}

/**
 * Pasting: an image goes to `onImages` to be kept and put in the note; a web
 * address pasted over selected words makes them a link to it.
 */
function pasting(onImages: (files: File[]) => void) {
  return EditorView.domEventHandlers({
    paste(event, view) {
      const files = imageFiles(event.clipboardData);
      if (files.length > 0) {
        event.preventDefault();
        onImages(files);
        return true;
      }
      const text = event.clipboardData?.getData("text/plain") ?? "";
      const { main } = view.state.selection;
      if (main.empty || !isUrl(text)) return false;
      const words = view.state.sliceDoc(main.from, main.to);
      if (words.includes("\n")) return false;
      event.preventDefault();
      const link = `[${words}](${text.trim()})`;
      view.dispatch({
        changes: { from: main.from, to: main.to, insert: link },
        selection: { anchor: main.from + link.length },
        userEvent: "input.paste",
      });
      return true;
    },
  });
}

/**
 * Typing Nepali in English letters. When a word ends (a space or
 * punctuation), it's sent to the shell to turn into Devanagari and put back
 * if nothing moved meanwhile. The word being typed is never touched.
 */
export const setNepali = StateEffect.define<boolean>();
export const nepaliField = StateField.define<boolean>({
  create: () => false,
  update: (value, tr) => {
    for (const effect of tr.effects) if (effect.is(setNepali)) return effect.value;
    return value;
  },
});

/**
 * `@today`, `@tomorrow`, `@friday` mean nothing once that day has gone, so as
 * the word ends the shell is asked what day it means now, and the words become
 * that date (`@Poush 7`). Anything else after an `@` is left as typed.
 */
function dueTyping(dueWords: (word: string) => Promise<string | null>) {
  return EditorView.inputHandler.of((view, from, _to, text) => {
    if (!/^[\s.,!?;:)]$/.test(text)) return false;
    const line = view.state.doc.lineAt(from);
    const before = view.state.sliceDoc(line.from, from);
    const match = AT_WORD_END.exec(before);
    const word = match?.[2];
    if (!word) return false;
    const start = from - word.length;
    dueWords(word)
      .then((date) => {
        if (!date || view.state.sliceDoc(start, start + word.length) !== word) return;
        view.dispatch({ changes: { from: start, to: start + word.length, insert: date } });
      })
      .catch(() => {});
    return false;
  });
}

function nepaliTyping(transliterate: (word: string) => Promise<string>) {
  return EditorView.inputHandler.of((view, from, _to, text) => {
    if (!view.state.field(nepaliField) || !/^[\s.,!?;:)]$/.test(text)) return false;
    const line = view.state.doc.lineAt(from);
    const before = view.state.sliceDoc(line.from, from);
    const word = /[A-Za-z~]+$/.exec(before)?.[0];
    if (!word) return false;
    const start = from - word.length;
    transliterate(word)
      .then((nepali) => {
        if (nepali === word || view.state.sliceDoc(start, start + word.length) !== word) return;
        view.dispatch({ changes: { from: start, to: start + word.length, insert: nepali } });
      })
      .catch(() => {});
    return false;
  });
}

const markdownHighlight = HighlightStyle.define([
  { tag: tags.strong, fontWeight: "650", color: "var(--color-text)" },
  { tag: tags.emphasis, fontStyle: "italic" },
  { tag: tags.strikethrough, textDecoration: "line-through" },
  {
    tag: tags.monospace,
    fontFamily: "var(--font-mono, ui-monospace, monospace)",
    fontSize: "0.92em",
  },
  { tag: tags.quote, color: "var(--color-text-secondary)", fontStyle: "italic" },
  { tag: tags.url, color: "var(--color-accent-mark)" },
  { tag: [tags.processingInstruction, tags.meta], color: "var(--color-text-muted)" },
  // Code inside a fenced block, in the app's own colours so it reads in
  // either theme.
  { tag: [tags.keyword, tags.modifier, tags.controlKeyword], color: "var(--color-violet)" },
  { tag: [tags.string, tags.special(tags.string), tags.regexp], color: "var(--color-positive)" },
  { tag: [tags.number, tags.bool, tags.null, tags.atom], color: "var(--color-accent-mark)" },
  {
    tag: [tags.comment, tags.lineComment, tags.blockComment],
    color: "var(--color-text-muted)",
    fontStyle: "italic",
  },
  {
    tag: [
      tags.function(tags.variableName),
      tags.function(tags.propertyName),
      tags.definition(tags.function(tags.variableName)),
    ],
    color: "var(--color-weather-tint)",
  },
  { tag: [tags.typeName, tags.className, tags.namespace], color: "var(--color-holiday)" },
  { tag: [tags.propertyName, tags.attributeName], color: "var(--color-text-secondary)" },
  { tag: [tags.tagName], color: "var(--color-violet)" },
]);

const theme = EditorView.theme({
  "&": { fontSize: "14px", color: "var(--color-text)", backgroundColor: "transparent" },
  "&.cm-focused": { outline: "none" },
  ".cm-scroller": { fontFamily: "inherit", lineHeight: "1.55", overflow: "visible" },
  ".cm-content": { padding: "4px 0 40px", caretColor: "var(--color-accent-mark)" },
  ".cm-line": { padding: "0 2px" },
  ".cm-cursor": { borderLeftColor: "var(--color-accent-mark)", borderLeftWidth: "2px" },
  ".cm-selectionBackground, &.cm-focused .cm-selectionBackground": {
    backgroundColor: "color-mix(in srgb, var(--color-accent-mark) 28%, transparent) !important",
  },
  ".cm-placeholder": { color: "var(--color-text-muted)" },
});

/**
 * Text as it should be stored: pasted from a web page or a chat app it can
 * carry non-breaking spaces (a `#` followed by one is no heading), Windows
 * line endings, and invisible zero-width characters, all of which stop
 * Markdown from being recognised.
 */
export function cleanText(text: string): string {
  return text
    .replace(/\r\n?/g, "\n")
    .replace(/[\u00a0\u202f]/g, " ")
    .replace(/[\u200b\u2060\ufeff]/g, "");
}

/** Marks a change that came from another window: already saved, so not an
 * edit of this one's to save again. */
export const remoteEdit = Annotation.define<boolean>();

export interface EditorOptions {
  doc: string;
  cursor: number | null;
  placeholder: string;
  /** An edit made here: the text now, and what changed. */
  onChange: (doc: string, changes: ChangeSet) => void;
  onCursor: (pos: number) => void;
  onLink: (title: string) => void;
  transliterate: (word: string) => Promise<string>;
  /** The date an `@word` means now (`tomorrow` → `Poush 7`), or null. */
  dueWords: (word: string) => Promise<string | null>;
  /** What the slash menu offers, read each time it opens. */
  slash: () => SlashCommand[];
  loadImage: ImageLoader;
  /** Images pasted into the note, to keep and put in. */
  onImages: (files: File[]) => void;
  openUrl: (url: string) => void;
  /** The find bar's words, in the app's language. */
  phrases: Record<string, string>;
}

export function editorExtensions(options: EditorOptions): Extension[] {
  return [
    formatKeymap,
    history(),
    // A fenced block's language (```js, ```python) colours its code. Each
    // language is fetched the first time a note uses it, not before.
    markdown({ base: markdownLanguage, extensions: [GFM], codeLanguages: languages }),
    EditorView.clipboardInputFilter.of(cleanText),
    syntaxHighlighting(markdownHighlight),
    livePreview(options.loadImage, options.openUrl),
    tableField,
    clickBelowTable,
    checklistShortcut,
    removeMarker,
    nepaliField,
    nepaliTyping(options.transliterate),
    dueTyping(options.dueWords),
    linkClicks(options.onLink, options.openUrl),
    pasting(options.onImages),
    slashMenu(options.slash),
    // Find and replace inside the note: ⌘F / Ctrl+F, a bar at its top.
    search({ top: true }),
    highlightSelectionMatches(),
    EditorState.phrases.of(options.phrases),
    EditorView.lineWrapping,
    EditorView.contentAttributes.of({
      spellcheck: "true",
      autocorrect: "off",
      "aria-label": "Note",
    }),
    placeholderExt(options.placeholder),
    keymap.of([...searchKeymap, ...defaultKeymap, ...historyKeymap, indentWithTab]),
    theme,
    EditorView.updateListener.of((update) => {
      if (update.docChanged && !update.transactions.some((tr) => tr.annotation(remoteEdit))) {
        options.onChange(update.state.doc.toString(), update.changes);
      }
      if (update.selectionSet) options.onCursor(update.state.selection.main.head);
    }),
  ];
}

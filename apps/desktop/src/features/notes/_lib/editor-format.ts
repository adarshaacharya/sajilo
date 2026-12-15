import { type ChangeSpec, EditorSelection } from "@codemirror/state";
import { type EditorView, keymap } from "@codemirror/view";
import { focusTableAt } from "./editor-table";

/**
 * What the format bar, the slash menu and the shortcuts do to a note. Every
 * one edits the Markdown the note is kept as, so a note reads the same
 * anywhere it's opened, and acts on every line the selection touches.
 */

/** What a line is, by its Markdown marker. */
export type LineKind = "text" | "h1" | "h2" | "h3" | "bullet" | "number" | "task" | "quote";

/** A line's indent, then its marker, if it has one. */
const MARKER = /^(\s*)(#{1,6} |> ?|- \[[ xX]\] |[-*+] |\d+[.)] )?/;

function readLine(text: string): { indent: string; marker: string; kind: LineKind } {
  const match = MARKER.exec(text);
  const indent = match?.[1] ?? "";
  const marker = match?.[2] ?? "";
  let kind: LineKind = "text";
  if (/^#{1} /.test(marker)) kind = "h1";
  else if (/^#{2} /.test(marker)) kind = "h2";
  else if (/^#{3,6} /.test(marker)) kind = "h3";
  else if (marker.startsWith(">")) kind = "quote";
  else if (/^- \[/.test(marker)) kind = "task";
  else if (/^[-*+] /.test(marker)) kind = "bullet";
  else if (/^\d/.test(marker)) kind = "number";
  return { indent, marker, kind };
}

/** The lines the selection touches, each once. */
function selectedLines(view: EditorView) {
  const seen = new Set<number>();
  const lines = [];
  for (const range of view.state.selection.ranges) {
    const first = view.state.doc.lineAt(range.from).number;
    const last = view.state.doc.lineAt(range.to).number;
    for (let n = first; n <= last; n++) {
      if (seen.has(n)) continue;
      seen.add(n);
      lines.push(view.state.doc.line(n));
    }
  }
  return lines;
}

/**
 * Makes every selected line `kind`, or plain text again when they all
 * already are: the same button turns a list on and off. Numbers count on
 * from a numbered line just above.
 */
export function setLineKind(view: EditorView, kind: LineKind) {
  const touched = selectedLines(view);
  // Across several lines, the blank ones between paragraphs stay blank.
  const filled = touched.filter((line) => line.text.trim() !== "");
  const lines = touched.length > 1 && filled.length > 0 ? filled : touched;
  const all = lines.every((line) => readLine(line.text).kind === kind);
  const target: LineKind = all ? "text" : kind;
  let number = 1;
  const above = lines[0] && lines[0].number > 1 ? view.state.doc.line(lines[0].number - 1) : null;
  if (above) {
    const previous = /^\s*(\d+)[.)] /.exec(above.text);
    if (previous && target === "number") number = Number(previous[1]) + 1;
  }
  const changes: ChangeSpec[] = [];
  for (const line of lines) {
    const { indent, marker } = readLine(line.text);
    // Headings sit at the margin; everything else keeps its indent.
    const keep = target.startsWith("h") ? "" : indent;
    let insert = "";
    if (target === "h1") insert = "# ";
    else if (target === "h2") insert = "## ";
    else if (target === "h3") insert = "### ";
    else if (target === "bullet") insert = "- ";
    else if (target === "task") insert = "- [ ] ";
    else if (target === "quote") insert = "> ";
    else if (target === "number") insert = `${number++}. `;
    changes.push({
      from: line.from,
      to: line.from + indent.length + marker.length,
      insert: keep + insert,
    });
  }
  view.dispatch({ changes, scrollIntoView: true, userEvent: "input.format" });
  view.focus();
}

/**
 * Wraps the selection in `mark` (`**`, `*`, `~~`, `` ` ``), or unwraps it
 * when it's wrapped already; with nothing selected, puts an empty pair at
 * the cursor to type into.
 */
export function toggleWrap(view: EditorView, mark: string) {
  const { state } = view;
  const size = mark.length;
  view.dispatch(
    state.changeByRange((range) => {
      const before = state.sliceDoc(range.from - size, range.from);
      const after = state.sliceDoc(range.to, range.to + size);
      if (before === mark && after === mark) {
        return {
          changes: [
            { from: range.from - size, to: range.from },
            { from: range.to, to: range.to + size },
          ],
          range: EditorSelection.range(range.from - size, range.to - size),
        };
      }
      const text = state.sliceDoc(range.from, range.to);
      if (text.length > 2 * size && text.startsWith(mark) && text.endsWith(mark)) {
        return {
          changes: { from: range.from, to: range.to, insert: text.slice(size, -size) },
          range: EditorSelection.range(range.from, range.to - 2 * size),
        };
      }
      return {
        changes: { from: range.from, to: range.to, insert: `${mark}${text}${mark}` },
        range: text
          ? EditorSelection.range(range.from + size, range.to + size)
          : EditorSelection.cursor(range.from + size),
      };
    }),
    { userEvent: "input.format" },
  );
  view.focus();
}

/** Starts a `[[link]]` to another note, with the cursor inside it. */
export function linkNote(view: EditorView) {
  const { from, to } = view.state.selection.main;
  const text = view.state.sliceDoc(from, to);
  view.dispatch({
    changes: { from, to, insert: `[[${text}]]` },
    selection: { anchor: from + 2 + text.length },
    userEvent: "input.format",
  });
  view.focus();
}

/**
 * Puts `text` on lines of its own at the cursor: a divider, a code block, a
 * table. `cursor` is where in `text` the cursor lands.
 */
export function insertBlock(view: EditorView, text: string, cursor = text.length, select = 0) {
  const { state } = view;
  const line = state.doc.lineAt(state.selection.main.head);
  const blank = line.text.trim() === "";
  const from = blank ? line.from : line.to;
  const to = blank ? line.to : line.to;
  // A block needs a blank line above it to be read as one, not as more of
  // the paragraph it follows.
  const above = line.number > 1 ? state.doc.line(line.number - 1).text.trim() : "";
  const lead = blank ? (above === "" ? "" : "\n") : "\n\n";
  const nextLine = line.number < state.doc.lines ? state.doc.line(line.number + 1) : null;
  // A line below, so there's always somewhere to type after it.
  const trail = nextLine && nextLine.text.trim() === "" ? "" : "\n";
  view.dispatch({
    changes: { from, to, insert: `${lead}${text}${trail}` },
    selection: {
      anchor: from + lead.length + cursor,
      head: from + lead.length + cursor + select,
    },
    scrollIntoView: true,
    userEvent: "input.format",
  });
  view.focus();
}

/** Types `text` at the cursor, as if typed. */
export function insertText(view: EditorView, text: string) {
  view.dispatch(view.state.replaceSelection(text), { userEvent: "input.format" });
  view.focus();
}

export const DIVIDER = "---";

/** A fenced code block, the cursor on its empty middle line. */
export function insertCodeBlock(view: EditorView) {
  insertBlock(view, "```\n\n```", 4);
}

/** A two-column table with a header row and one empty row, its first
 * header cell focused and selected, to type over. */
export function insertTable(view: EditorView, header: string) {
  const row = `| ${header} 1 | ${header} 2 |`;
  const text = `${row}\n| --- | --- |\n|  |  |`;
  // The text cursor goes below the table; typing starts in its first cell.
  insertBlock(view, `${text}\n\n`, text.length);
  const start = view.state.selection.main.head - text.length;
  focusTableAt(view, start);
}

/**
 * Ticked checklist items move below the unticked ones in each checklist,
 * keeping their order otherwise. Returns whether anything moved.
 */
export function sinkTicked(view: EditorView): boolean {
  const { doc } = view.state;
  const changes: ChangeSpec[] = [];
  let n = 1;
  while (n <= doc.lines) {
    const start = n;
    const block: { text: string; done: boolean }[] = [];
    while (n <= doc.lines) {
      const text = doc.line(n).text;
      const task = /^(\s*)- \[([ xX])\] /.exec(text);
      if (!task || (task[1] ?? "") !== "") break;
      block.push({ text, done: task[2] !== " " });
      n++;
    }
    if (block.length === 0) {
      n++;
      continue;
    }
    const sorted = [...block.filter((item) => !item.done), ...block.filter((item) => item.done)];
    if (sorted.some((item, i) => item !== block[i])) {
      changes.push({
        from: doc.line(start).from,
        to: doc.line(n - 1).to,
        insert: sorted.map((item) => item.text).join("\n"),
      });
    }
  }
  if (changes.length === 0) return false;
  view.dispatch({ changes, userEvent: "input.format" });
  return true;
}

/** The cursor's line as plain words, its list marker and box taken off: what
 * becomes a day plan's title. */
export function lineWords(view: EditorView): string {
  const line = view.state.doc.lineAt(view.state.selection.main.head);
  const { indent, marker } = readLine(line.text);
  return line.text.slice(indent.length + marker.length).trim();
}

/** Runs a format command and reports it handled, for a keymap. */
const handled = (format: (view: EditorView) => void) => (view: EditorView) => {
  format(view);
  return true;
};

/** The same shortcuts as Apple Notes and Google Docs, where they agree. */
export const formatKeymap = keymap.of([
  { key: "Mod-b", run: handled((view) => toggleWrap(view, "**")) },
  { key: "Mod-i", run: handled((view) => toggleWrap(view, "*")) },
  { key: "Mod-Shift-x", run: handled((view) => toggleWrap(view, "~~")) },
  { key: "Mod-e", run: handled((view) => toggleWrap(view, "`")) },
  { key: "Mod-Shift-l", run: handled((view) => setLineKind(view, "task")) },
  { key: "Mod-Shift-8", run: handled((view) => setLineKind(view, "bullet")) },
  { key: "Mod-Shift-7", run: handled((view) => setLineKind(view, "number")) },
  { key: "Mod-Shift-h", run: handled((view) => setLineKind(view, "h2")) },
  { key: "Mod-k", run: handled(linkNote) },
]);

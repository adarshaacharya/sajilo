import { syntaxTree } from "@codemirror/language";
import { type EditorState, RangeSetBuilder, StateField } from "@codemirror/state";
import { Decoration, type DecorationSet, EditorView, WidgetType } from "@codemirror/view";

/**
 * A Markdown table, always shown and edited as a table: type in a cell,
 * Tab and Shift+Tab move cell to cell, Enter goes down a row (adding one at
 * the bottom), and the small buttons add a row or a column. Every edit
 * writes the `|` rows back into the note, so it stays plain Markdown.
 */

type Grid = string[][];

/** A row's cells, its outer pipes and padding taken off. */
function cells(line: string): string[] {
  const trimmed = line.trim().replace(/^\|/, "").replace(/\|$/, "");
  return trimmed.split(/(?<!\\)\|/).map((cell) => cell.trim().replace(/\\\|/g, "|"));
}

/** Header first, divider row dropped, every row as wide as the header. */
function parse(text: string): Grid {
  const [head = "", , ...body] = text.split("\n");
  const header = cells(head);
  return [header, ...body.map((line) => header.map((_, i) => cells(line)[i] ?? ""))];
}

function write(grid: Grid): string {
  const escapeCell = (cell: string) => cell.replace(/\|/g, "\\|").replace(/\n/g, " ");
  const row = (r: string[]) => `| ${r.map(escapeCell).join(" | ")} |`;
  const [header = [], ...body] = grid;
  return [row(header), row(header.map(() => "---")), ...body.map(row)].join("\n");
}

/** Puts the cursor in the first cell of the table starting at `pos`. */
export function focusTableAt(view: EditorView, pos: number) {
  const focus = () => {
    for (const wrap of view.dom.querySelectorAll<HTMLElement>(".cm-note-table")) {
      if (view.posAtDOM(wrap) !== pos) continue;
      const input = wrap.querySelector<HTMLInputElement>("input");
      input?.focus();
      input?.select();
      return true;
    }
    return false;
  };
  if (!focus()) requestAnimationFrame(focus);
}

type MenuEntry = [label: string, enabled: boolean, run: () => void] | null;

/** A cell's right-click menu, in the app's own menu style. */
function openCellMenu(view: EditorView, event: MouseEvent, entries: MenuEntry[]) {
  document.querySelector(".cm-note-table__menu")?.remove();
  const menu = document.createElement("div");
  menu.className = "notes-menu cm-note-table__menu";
  menu.setAttribute("role", "menu");

  const close = () => {
    menu.remove();
    document.removeEventListener("mousedown", outside, true);
  };
  const outside = (e: MouseEvent) => {
    if (!menu.contains(e.target as Node)) close();
  };
  for (const entry of entries) {
    if (!entry) {
      const divider = document.createElement("div");
      divider.className = "notes-menu__divider";
      menu.append(divider);
      continue;
    }
    const [label, enabled, run] = entry;
    if (!enabled) continue;
    const item = document.createElement("button");
    item.type = "button";
    item.className = `notes-menu__item${label.startsWith("Delete") ? " is-danger" : ""}`;
    item.textContent = view.state.phrase(label);
    item.addEventListener("mousedown", (e) => {
      e.preventDefault();
      close();
      run();
    });
    menu.append(item);
  }
  // On the page itself: an ancestor's transform would shift a fixed menu.
  document.body.append(menu);
  // Beside the cell clicked: under it, or over it when the window has no
  // room below, its left edge lined up with the cell's.
  const cell = (event.target as HTMLElement).getBoundingClientRect();
  const { width, height } = menu.getBoundingClientRect();
  const x = Math.min(cell.left, window.innerWidth - width - 6);
  const below = cell.bottom + 4;
  const y = below + height > window.innerHeight - 6 ? cell.top - height - 4 : below;
  menu.style.left = `${Math.max(6, x)}px`;
  menu.style.top = `${Math.max(6, y)}px`;
  document.addEventListener("mousedown", outside, true);
}

class TableWidget extends WidgetType {
  constructor(readonly text: string) {
    super();
  }
  eq(other: TableWidget) {
    return other.text === this.text;
  }

  toDOM(view: EditorView) {
    const wrap = document.createElement("div");
    wrap.className = "cm-note-table";
    this.fill(wrap, view, parse(this.text));
    return wrap;
  }

  /** Typing changes the text, not the table's shape: keep the cells (and
   * the one being typed in) rather than drawing them again. */
  updateDOM(dom: HTMLElement, view: EditorView) {
    const grid = parse(this.text);
    const inputs = dom.querySelectorAll<HTMLInputElement>("input");
    const shape =
      grid.flat().length === inputs.length && dom.querySelectorAll("tr").length === grid.length;
    if (!shape) {
      const active = document.activeElement as HTMLInputElement | null;
      const at =
        active && dom.contains(active)
          ? [Number(active.dataset.r), Number(active.dataset.c)]
          : null;
      dom.replaceChildren();
      this.fill(dom, view, grid);
      if (at)
        dom.querySelector<HTMLInputElement>(`input[data-r="${at[0]}"][data-c="${at[1]}"]`)?.focus();
      return true;
    }
    for (const input of inputs) {
      const value = grid[Number(input.dataset.r)]?.[Number(input.dataset.c)] ?? "";
      if (input !== document.activeElement && input.value !== value) input.value = value;
    }
    return true;
  }

  private fill(wrap: HTMLElement, view: EditorView, grid: Grid) {
    const table = document.createElement("table");
    const width = grid[0]?.length ?? 0;

    const read = (): Grid => {
      const next: Grid = grid.map((row) => row.map(() => ""));
      for (const input of wrap.querySelectorAll<HTMLInputElement>("input")) {
        const row = next[Number(input.dataset.r)];
        if (row) row[Number(input.dataset.c)] = input.value;
      }
      return next;
    };
    const commit = (next: Grid) => {
      const from = view.posAtDOM(wrap);
      const line = view.state.doc.lineAt(from);
      let end = line.number;
      while (end < view.state.doc.lines && /^\s*\|/.test(view.state.doc.line(end + 1).text)) end++;
      view.dispatch({
        changes: { from: line.from, to: view.state.doc.line(end).to, insert: write(next) },
        userEvent: "input.table",
      });
    };
    // At once when the cell is there; a new row or column is drawn by the
    // next update, so its cell is focused once that has run.
    const focusCell = (r: number, c: number) => {
      const find = () =>
        wrap.querySelector<HTMLInputElement>(`input[data-r="${r}"][data-c="${c}"]`);
      const now = find();
      if (now) {
        now.focus();
        now.select();
      } else
        queueMicrotask(() => {
          const later = find();
          later?.focus();
          later?.select();
        });
    };

    grid.forEach((row, r) => {
      const tr = document.createElement("tr");
      row.forEach((value, c) => {
        const cell = document.createElement(r === 0 ? "th" : "td");
        const input = document.createElement("input");
        input.value = value;
        input.dataset.r = String(r);
        input.dataset.c = String(c);
        input.spellcheck = true;
        input.addEventListener("input", () => commit(read()));
        input.addEventListener("keydown", (event) => {
          const last = r === grid.length - 1;
          if (event.key === "Tab") {
            event.preventDefault();
            const index = r * width + c + (event.shiftKey ? -1 : 1);
            if (index < 0) return;
            if (index >= grid.length * width) {
              commit([...read(), Array(width).fill("")]);
              focusCell(r + 1, 0);
            } else focusCell(Math.floor(index / width), index % width);
          } else if (event.key === "Enter") {
            event.preventDefault();
            if (last) commit([...read(), Array(width).fill("")]);
            focusCell(r + 1, c);
          } else if (event.key === "ArrowUp" && r > 0) {
            event.preventDefault();
            focusCell(r - 1, c);
          } else if (event.key === "ArrowDown" && !last) {
            event.preventDefault();
            focusCell(r + 1, c);
          } else if (event.key === "Escape" || (event.key === "ArrowDown" && last)) {
            // Out of the table, onto the line below it.
            event.preventDefault();
            const after = view.state.doc.lineAt(view.posAtDOM(wrap));
            let end = after.number;
            while (end < view.state.doc.lines && /^\s*\|/.test(view.state.doc.line(end + 1).text))
              end++;
            const to = view.state.doc.line(end).to;
            const below = end < view.state.doc.lines;
            view.dispatch({
              changes: below ? undefined : { from: to, insert: "\n" },
              selection: { anchor: to + 1 },
            });
            view.focus();
          } else if (
            event.key === "Backspace" &&
            r > 0 &&
            read()[r]?.every((cell) => cell === "") &&
            grid.length > 2
          ) {
            // Backspace in an empty row takes the row away.
            event.preventDefault();
            commit(read().filter((_, i) => i !== r));
            focusCell(r - 1, c);
          }
        });
        input.addEventListener("contextmenu", (event) => {
          event.preventDefault();
          openCellMenu(view, event, [
            [
              "Add row above",
              r > 0,
              () => {
                const next = read();
                next.splice(r, 0, Array(width).fill(""));
                commit(next);
                focusCell(r, c);
              },
            ],
            [
              "Add row below",
              true,
              () => {
                const next = read();
                next.splice(r + 1, 0, Array(width).fill(""));
                commit(next);
                focusCell(r + 1, c);
              },
            ],
            [
              "Delete row",
              r > 0 && grid.length > 2,
              () => {
                commit(read().filter((_, i) => i !== r));
                focusCell(Math.min(r, grid.length - 2), c);
              },
            ],
            null,
            [
              "Add column left",
              true,
              () => {
                commit(read().map((row) => [...row.slice(0, c), "", ...row.slice(c)]));
                focusCell(r, c);
              },
            ],
            [
              "Add column right",
              true,
              () => {
                commit(read().map((row) => [...row.slice(0, c + 1), "", ...row.slice(c + 1)]));
                focusCell(r, c + 1);
              },
            ],
            [
              "Delete column",
              width > 1,
              () => {
                commit(read().map((row) => row.filter((_, i) => i !== c)));
                focusCell(r, Math.min(c, width - 2));
              },
            ],
            null,
            [
              "Delete table",
              true,
              () => {
                const from = view.posAtDOM(wrap);
                const line = view.state.doc.lineAt(from);
                let end = line.number;
                while (
                  end < view.state.doc.lines &&
                  /^\s*\|/.test(view.state.doc.line(end + 1).text)
                )
                  end++;
                view.dispatch({
                  changes: { from: line.from, to: view.state.doc.line(end).to },
                  selection: { anchor: line.from },
                });
                view.focus();
              },
            ],
          ]);
        });
        cell.append(input);
        tr.append(cell);
      });
      if (r === 0) {
        const thead = document.createElement("thead");
        thead.append(tr);
        table.append(thead);
      } else {
        let tbody = table.tBodies[0];
        if (!tbody) {
          tbody = document.createElement("tbody");
          table.append(tbody);
        }
        tbody.append(tr);
      }
    });

    const addRow = document.createElement("button");
    addRow.type = "button";
    addRow.className = "cm-note-table__add is-row";
    addRow.textContent = "+";
    addRow.title = "Add row";
    addRow.addEventListener("mousedown", (event) => {
      event.preventDefault();
      commit([...read(), Array(width).fill("")]);
      focusCell(grid.length, 0);
    });
    const addColumn = document.createElement("button");
    addColumn.type = "button";
    addColumn.className = "cm-note-table__add is-column";
    addColumn.textContent = "+";
    addColumn.title = "Add column";
    addColumn.addEventListener("mousedown", (event) => {
      event.preventDefault();
      commit(read().map((row) => [...row, ""]));
      focusCell(0, width);
    });

    const frame = document.createElement("div");
    frame.className = "cm-note-table__frame";
    frame.append(table, addColumn);
    wrap.append(frame, addRow);
  }

  ignoreEvent() {
    return true;
  }
}

function tables(state: EditorState): DecorationSet {
  const builder = new RangeSetBuilder<Decoration>();
  syntaxTree(state).iterate({
    enter: (node) => {
      if (node.name !== "Table") return;
      const from = state.doc.lineAt(node.from).from;
      // Markdown counts a line typed straight after a table as one more row;
      // here the table ends at its last `|` row, and the line is text.
      let end = state.doc.lineAt(from).number;
      const lastLine = state.doc.lineAt(node.to).number;
      while (end < lastLine && /^\s*\|/.test(state.doc.line(end + 1).text)) end++;
      const to = state.doc.line(end).to;
      const text = state.sliceDoc(from, to);
      if (text.split("\n").length < 2) return false;
      builder.add(from, to, Decoration.replace({ widget: new TableWidget(text), block: true }));
      return false;
    },
  });
  return builder.finish();
}

export const tableField = StateField.define<DecorationSet>({
  create: tables,
  update(value, transaction) {
    if (
      transaction.docChanged ||
      syntaxTree(transaction.state) !== syntaxTree(transaction.startState)
    ) {
      return tables(transaction.state);
    }
    return value;
  },
  provide: (field) => [
    EditorView.decorations.from(field),
    EditorView.atomicRanges.of((view) => view.state.field(field)),
  ],
});

/** A table at the very end of a note leaves nowhere to click after it:
 * a click below it adds an empty line there and puts the cursor on it. */
export const clickBelowTable = EditorView.domEventHandlers({
  mousedown(event, view) {
    const { doc } = view.state;
    const last = doc.line(doc.lines);
    if (!/^\s*\|/.test(last.text)) return false;
    const bottom =
      view.coordsAtPos(last.to, 1)?.bottom ?? view.contentDOM.getBoundingClientRect().bottom;
    const table = [...view.dom.querySelectorAll<HTMLElement>(".cm-note-table")].pop();
    const edge = Math.max(bottom, table?.getBoundingClientRect().bottom ?? 0);
    if (event.clientY <= edge) return false;
    event.preventDefault();
    view.dispatch({
      changes: { from: last.to, insert: "\n\n" },
      selection: { anchor: last.to + 2 },
    });
    view.focus();
    return true;
  },
});

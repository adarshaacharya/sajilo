import {
  autocompletion,
  type Completion,
  type CompletionContext,
  type CompletionResult,
} from "@codemirror/autocomplete";
import { syntaxTree } from "@codemirror/language";
import type { EditorView } from "@codemirror/view";

/**
 * Type `/` at the start of a line or after a space for a menu of what a note
 * can hold: headings, lists, a checklist, a quote, a divider, code, a
 * table, today's date, a picture. Keep typing to narrow it ("/tab"), in
 * English or Nepali; Enter or a click puts it in. Nobody has to know the
 * Markdown behind any of it.
 */
export interface SlashCommand {
  id: string;
  label: string;
  /** What it writes, in small type beside it: `##`, `- [ ]`, `---`. */
  hint: string;
  /** A short glyph in front, standing in for an icon. */
  glyph: string;
  /** Other words it's found by, in either language. */
  keywords: string[];
  run: (view: EditorView) => void;
}

const fold = (text: string) => text.toLocaleLowerCase().normalize("NFC");

function matches(command: SlashCommand, query: string): boolean {
  if (!query) return true;
  const q = fold(query);
  return [command.label, command.id, ...command.keywords].some(
    (word) =>
      fold(word)
        .split(/\s+/)
        .some((part) => part.startsWith(q)) || fold(word).startsWith(q),
  );
}

function source(commands: () => SlashCommand[]) {
  return (context: CompletionContext): CompletionResult | null => {
    const typed = context.matchBefore(/(?:^|\s)\/[\p{L}\p{M}\p{N}-]*$/u);
    if (!typed) return null;
    const slash = typed.from + typed.text.indexOf("/");
    // Inside code, a `/` is a path or a comment, not a menu.
    const node = syntaxTree(context.state).resolveInner(slash, -1);
    for (let at: typeof node | null = node; at; at = at.parent) {
      if (/Code|URL|Link/.test(at.name)) return null;
    }
    const query = context.state.sliceDoc(slash + 1, context.pos);
    const options: Completion[] = commands()
      .filter((command) => matches(command, query))
      .map((command, index) => ({
        label: command.label,
        detail: command.hint,
        type: command.glyph,
        boost: -index,
        apply: (view, _completion, from, to) => {
          view.dispatch({ changes: { from, to } });
          command.run(view);
        },
      }));
    if (options.length === 0) return null;
    return { from: slash, to: context.pos, options, filter: false };
  };
}

/** The menu, styled as the app's own (see `.cm-tooltip-autocomplete` in
 * index.css). The glyph travels in `type`, drawn before the label. */
export function slashMenu(commands: () => SlashCommand[]) {
  return autocompletion({
    override: [source(commands)],
    icons: false,
    closeOnBlur: true,
    maxRenderedOptions: 20,
    tooltipClass: () => "cm-note-slash",
    addToOptions: [
      {
        render: (completion) => {
          const glyph = document.createElement("span");
          glyph.className = "cm-note-slash-glyph";
          glyph.textContent = completion.type ?? "";
          return glyph;
        },
        position: 20,
      },
    ],
  });
}

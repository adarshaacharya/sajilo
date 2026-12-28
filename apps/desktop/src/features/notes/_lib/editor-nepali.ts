import { isolateHistory } from "@codemirror/commands";
import {
  type EditorState,
  type Extension,
  Prec,
  type Range as RangeOf,
  RangeSet,
  StateEffect,
  StateField,
} from "@codemirror/state";
import {
  Decoration,
  type DecorationSet,
  EditorView,
  keymap,
  showTooltip,
  type Tooltip,
  ViewPlugin,
  type ViewUpdate,
} from "@codemirror/view";

/** What typing Nepali needs from the shell. */
export interface NepaliTyping {
  /** A word as Nepali, given the line before it. */
  transliterate: (word: string, before: string) => Promise<string>;
  /** The spellings a word typed in English letters can be changed to. */
  choices: (typed: string) => Promise<string[]>;
  /** Keeps the spelling chosen for a word, for next time. */
  remember: (typed: string, spelling: string) => void;
}

/** A word turned while this note has been open: where it stands, what it says
 * and the English letters it came from. */
interface Turned {
  from: number;
  to: number;
  typed: string;
  spelling: string;
}

/** The open menu. `active` is the item the arrow keys are on; null when it
 * was opened with a click, so the arrows still move the cursor. */
interface Spellings extends Turned {
  choices: string[];
  active: number | null;
}

export const setNepali = StateEffect.define<boolean>();
const nepaliField = StateField.define<boolean>({
  create: () => false,
  update: (value, tr) => {
    for (const effect of tr.effects) if (effect.is(setNepali)) return effect.value;
    return value;
  },
});

const addTurned = StateEffect.define<Turned>();

function turnedMark({ from, to, typed, spelling }: Turned): RangeOf<Decoration> {
  return Decoration.mark({ class: "cm-note-turned", typed, spelling }).range(from, to);
}

/**
 * The words turned so far, so each can be given another spelling. Known only
 * while the note is open: the note keeps plain text. A word edited by hand no
 * longer says what it was turned to, and is let go.
 */
const turnedField = StateField.define<DecorationSet>({
  create: () => RangeSet.empty,
  update: (turned, tr) => {
    let next = turned;
    if (tr.docChanged) {
      next = next.map(tr.changes).update({
        filter: (from, to, mark) => tr.state.sliceDoc(from, to) === mark.spec.spelling,
      });
    }
    for (const effect of tr.effects) {
      if (effect.is(addTurned)) next = next.update({ add: [turnedMark(effect.value)] });
    }
    return next;
  },
  provide: (field) =>
    EditorView.decorations.compute([field, nepaliField], (state) =>
      state.field(nepaliField) ? state.field(field) : Decoration.none,
    ),
});

/** The turned word at `pos`, if typing Nepali is on and there is one. */
function turnedAt(state: EditorState, pos: number): Turned | null {
  if (!state.field(nepaliField)) return null;
  let found: Turned | null = null;
  state.field(turnedField).between(pos, pos, (from, to, mark) => {
    found = { from, to, typed: mark.spec.typed, spelling: mark.spec.spelling };
    return false;
  });
  return found;
}

/** Words sent to be turned, each kept at its place: when typing outruns the
 * answers, turning one word moves the ones after it. */
const waitingWords = ViewPlugin.fromClass(
  class {
    readonly starts = new Set<{ at: number }>();
    update(update: ViewUpdate) {
      if (update.docChanged)
        for (const start of this.starts) start.at = update.changes.mapPos(start.at, 1);
    }
  },
);

/**
 * When a word ends (a space or punctuation), it's sent to the shell to turn
 * into Devanagari and put back if it's still there. The word being typed is
 * never touched.
 */
function turnWords({ transliterate }: NepaliTyping): Extension {
  const onInput = EditorView.inputHandler.of((view, from, _to, text) => {
    if (!view.state.field(nepaliField) || !/^[\s.,!?;:)]$/.test(text)) return false;
    const line = view.state.doc.lineAt(from);
    const before = view.state.sliceDoc(line.from, from);
    const typed = /[A-Za-z~]+$/.exec(before)?.[0];
    if (!typed) return false;
    const waiting = view.plugin(waitingWords)?.starts;
    const start = { at: from - typed.length };
    waiting?.add(start);
    transliterate(typed, before.slice(0, -typed.length))
      .then((spelling) => {
        const at = start.at;
        if (view.state.sliceDoc(at, at + typed.length) !== typed) return;
        const turned = addTurned.of({ from: at, to: at + spelling.length, typed, spelling });
        // An English word stays as it is, but can still be made Nepali.
        if (spelling === typed) view.dispatch({ effects: turned });
        else replaceWord(view, at, at + typed.length, spelling, turned);
      })
      .catch(() => {})
      .finally(() => waiting?.delete(start));
    return false;
  });
  return [waitingWords, onInput];
}

function replaceWord(
  view: EditorView,
  from: number,
  to: number,
  insert: string,
  turned: StateEffect<Turned>,
) {
  const { head, empty } = view.state.selection.main;
  const inWord = empty && head >= from && head <= to;
  view.dispatch({
    changes: { from, to, insert },
    // A cursor in the word goes to its end, ready to type on.
    selection: inWord ? { anchor: from + insert.length } : undefined,
    effects: turned,
    // Its own step, so one undo brings back the word as it was.
    annotations: isolateHistory.of("full"),
  });
}

const showSpellings = StateEffect.define<Spellings | null>();

const spellingsField = StateField.define<Spellings | null>({
  create: () => null,
  update: (open, tr) => {
    for (const effect of tr.effects) if (effect.is(showSpellings)) return effect.value;
    // Typing or moving the cursor means the menu wasn't wanted.
    return tr.docChanged || tr.selection ? null : open;
  },
});

function spellingsMenu(typing: NepaliTyping): Extension {
  const pick = (view: EditorView, open: Spellings, spelling: string) => {
    if (view.state.field(spellingsField) !== open) return;
    const { from, to, typed } = open;
    if (spelling === open.spelling) {
      view.dispatch({ effects: showSpellings.of(null) });
      return;
    }
    const turned = addTurned.of({ from, to: from + spelling.length, typed, spelling });
    replaceWord(view, from, to, spelling, turned);
    typing.remember(typed, spelling);
  };

  const open = async (view: EditorView, turned: Turned, active: number | null) => {
    const offered = await typing.choices(turned.typed).catch((): string[] => []);
    // Asked for one word; by now it may be gone or another.
    const now = turnedAt(view.state, turned.from);
    if (offered.length === 0 || now?.from !== turned.from || now.spelling !== turned.spelling)
      return;
    // One chosen earlier may no longer be offered; it still shows as chosen.
    const choices = offered.includes(now.spelling) ? offered : [now.spelling, ...offered];
    view.dispatch({ effects: showSpellings.of({ ...now, choices, active }) });
  };

  const tooltip = (menu: Spellings): Tooltip => ({
    pos: menu.from,
    create: (view) => {
      const dom = document.createElement("div");
      dom.className = "cm-note-spellings";
      dom.setAttribute("role", "menu");
      dom.setAttribute("aria-label", view.state.phrase("Other spellings"));
      // The cursor stays in the note.
      dom.addEventListener("mousedown", (event) => event.preventDefault());
      for (const [at, choice] of menu.choices.entries()) {
        const item = document.createElement("button");
        item.type = "button";
        item.tabIndex = -1;
        const chosen = choice === menu.spelling;
        item.className = `notes-menu__item${at === menu.active ? " is-active" : ""}`;
        item.setAttribute("role", "menuitemradio");
        item.setAttribute("aria-checked", String(chosen));
        item.textContent = choice;
        // On the press, before anything the click causes can close the menu.
        // `click` is what a screen reader sends, with no press before it.
        item.addEventListener("mousedown", (event) => {
          if (event.button === 0) pick(view, menu, choice);
        });
        item.addEventListener("click", () => pick(view, menu, choice));
        dom.append(item);
      }
      return { dom, offset: { x: 0, y: 4 } };
    },
  });

  const move = (by: number) => (view: EditorView) => {
    const menu = view.state.field(spellingsField);
    if (!menu || menu.active === null) return false;
    const active = (menu.active + by + menu.choices.length) % menu.choices.length;
    view.dispatch({ effects: showSpellings.of({ ...menu, active }) });
    return true;
  };

  return [
    spellingsField,
    showTooltip.compute([spellingsField], (state) => {
      const menu = state.field(spellingsField);
      return menu && tooltip(menu);
    }),
    EditorView.domEventHandlers({
      click: (event, view) => {
        // One plain click, not the end of selecting or a double click.
        if (event.detail !== 1 || event.button !== 0 || event.shiftKey) return false;
        const mark = (event.target as HTMLElement).closest?.(".cm-note-turned");
        if (!mark || !view.state.selection.main.empty) return false;
        const turned = turnedAt(view.state, view.posAtDOM(mark));
        if (turned) void open(view, turned, null);
        return false;
      },
      blur: (_event, view) => {
        // The window losing focus leaves the cursor in the note, and the menu.
        if (view.root.activeElement === view.contentDOM) return false;
        if (view.state.field(spellingsField)) view.dispatch({ effects: showSpellings.of(null) });
        return false;
      },
    }),
    Prec.highest(
      keymap.of([
        {
          // The word the cursor is in, or has just left with a space.
          key: "Mod-.",
          run: (view) => {
            const { head } = view.state.selection.main;
            const turned =
              turnedAt(view.state, head) ?? turnedAt(view.state, Math.max(0, head - 1));
            if (!turned) return false;
            void open(view, turned, 0);
            return true;
          },
        },
        { key: "ArrowDown", run: move(1) },
        { key: "ArrowUp", run: move(-1) },
        {
          key: "Enter",
          run: (view) => {
            const menu = view.state.field(spellingsField);
            const spelling = menu?.choices[menu.active ?? -1];
            if (!menu || spelling === undefined) return false;
            pick(view, menu, spelling);
            return true;
          },
        },
        {
          key: "Escape",
          run: (view) => {
            if (!view.state.field(spellingsField)) return false;
            view.dispatch({ effects: showSpellings.of(null) });
            return true;
          },
        },
      ]),
    ),
  ];
}

/** Typing Nepali in English letters, and choosing another spelling for a word
 * it turned: a click on it, or ⌘. / Ctrl+. with the cursor by it. */
export function nepaliTyping(typing: NepaliTyping): Extension {
  return [nepaliField, turnedField, turnWords(typing), spellingsMenu(typing)];
}

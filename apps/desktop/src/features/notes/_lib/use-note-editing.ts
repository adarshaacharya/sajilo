import { ChangeSet, EditorState, Text } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useSettings } from "../../../shared/context/settings-context";
import { openExternalLink } from "../../../shared/lib/external-link";
import { api } from "../../../shared/lib/ipc";
import type { NoteChanged } from "../../../types/api/NoteChanged";
import type { NoteDocument } from "../../../types/api/NoteDocument";
import { cleanText, editorExtensions, remoteEdit } from "./editor";
import { insertBlock, lineWords } from "./editor-format";
import { IMAGE_SCHEME, imageMarkdown } from "./editor-media";
import { type NoteCommand, noteCommands, slashCommands } from "./note-commands";

/** Every window hears this when a note changes; see `commands::notes::CHANGED`. */
export const NOTES_CHANGED = "sajilo://notes-changed";

/** How long after the last keystroke a note is saved, and the cursor's place
 * remembered. */
const SAVE_AFTER_MS = 600;
const CURSOR_AFTER_MS = 1500;

/** What the shell says when a save started from an older revision. */
const CONFLICT = "changed since you opened it";

export type SaveState = "saved" | "saving" | "failed";

/** Image files a note takes, as the file picker and a drop filter them. */
const IMAGE_EXTENSIONS = ["png", "jpg", "jpeg", "gif", "webp", "heic", "heif", "bmp"];
const isImagePath = (path: string) =>
  IMAGE_EXTENSIONS.includes(path.split(".").pop()?.toLowerCase() ?? "");

/** Kept images, fetched once per window and shown from memory after. */
const images = new Map<string, Promise<string>>();

function loadImage(src: string): Promise<string> {
  if (/^https?:\/\//i.test(src)) return Promise.resolve(src);
  if (!src.startsWith(IMAGE_SCHEME)) return Promise.reject(new Error("unknown image"));
  const id = src.slice(IMAGE_SCHEME.length);
  let found = images.get(id);
  if (!found) {
    found = api
      .notesImage(id)
      .then((bytes) => URL.createObjectURL(new Blob([bytes], { type: "image/jpeg" })));
    found.catch(() => images.delete(id));
    images.set(id, found);
  }
  return found;
}

/** CodeMirror's find bar, in the app's words. */
function findPhrases(t: ReturnType<typeof useSettings>["t"]): Record<string, string> {
  return {
    Find: t("notes.find"),
    Replace: t("notes.find-replace-with"),
    next: t("notes.find-next"),
    previous: t("notes.find-previous"),
    all: t("notes.find-all"),
    "match case": t("notes.find-match-case"),
    "by word": t("notes.find-by-word"),
    regexp: t("notes.find-regexp"),
    replace: t("notes.find-replace"),
    "replace all": t("notes.find-replace-all"),
    close: t("notes.find-close"),
    "Add row above": t("notes.table-row-above"),
    "Add row below": t("notes.table-row-below"),
    "Delete row": t("notes.table-row-delete"),
    "Add column left": t("notes.table-col-left"),
    "Add column right": t("notes.table-col-right"),
    "Delete column": t("notes.table-col-delete"),
    "Delete table": t("notes.table-delete"),
    "Other spellings": t("typing.other-spellings"),
  };
}

/** The one edit that turns `from` into `to`: what differs between the end of
 * their common start and the start of their common end. */
function difference(from: string, to: string): ChangeSet {
  let start = 0;
  const shortest = Math.min(from.length, to.length);
  while (start < shortest && from.charCodeAt(start) === to.charCodeAt(start)) start++;
  let end = 0;
  while (
    end < shortest - start &&
    from.charCodeAt(from.length - 1 - end) === to.charCodeAt(to.length - 1 - end)
  ) {
    end++;
  }
  return ChangeSet.of(
    [{ from: start, to: from.length - end, insert: to.slice(start, to.length - end) }],
    from.length,
  );
}

/** Calls `run` with every note change any window makes, until unmounted. */
export function useNotesChanged(run: (change: NoteChanged) => void) {
  const latest = useRef(run);
  latest.current = run;
  useEffect(() => {
    let stop: (() => void) | undefined;
    let live = true;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<NoteChanged>(NOTES_CHANGED, (event) => latest.current(event.payload)),
      )
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      })
      .catch(() => {});
    return () => {
      live = false;
      stop?.();
    };
  }, []);
}

/**
 * One note open in an editor, kept saved and kept up with other windows.
 *
 * Saved a moment after typing stops, and again on the way out, so nothing
 * typed is lost to closing a window. Each save names the revision it started
 * from, and the shell refuses one that would overwrite newer text.
 *
 * The same note can be open in the popover, the Notes window and a sticky at
 * once. When another window saves it, this one fetches the new text and
 * folds it in: its own unsaved edits are moved through the other window's
 * change rather than lost or written over it, and the cursor stays where it
 * was. A save refused because the other window got there first does the
 * same, then saves again.
 */
export function useNoteEditing({
  id,
  placeholder,
  focus = true,
  line,
  onOpenTitle,
  onChanged,
  onGone,
  onSaveFailed,
  onToast,
}: {
  id: string;
  placeholder: string;
  /** Put the cursor in the note once it opens. */
  focus?: boolean;
  /** A line to open at (from 0), its end: an item picked in Tasks. Without
   * one, the cursor goes back to where it was left. */
  line?: number;
  onOpenTitle: (title: string) => void;
  /** After each save, for lists to refresh. */
  onChanged: () => void;
  /** The note went to the Trash or was deleted, in any window. */
  onGone?: () => void;
  onSaveFailed: (message: string) => void;
  /** A word after an action that isn't a save: added to day plans, an image
   * that couldn't be read. Without one, it goes to `onSaveFailed`. */
  onToast?: (text: string) => void;
}) {
  const { t } = useSettings();
  /** The note as it opened, which the editor is made from once. */
  const [opened, setOpened] = useState<NoteDocument | null>(null);
  /** The same, kept current: its folder and backlinks move on with saves
   * from other windows; its text is the editor's. */
  const [doc, setDoc] = useState<NoteDocument | null>(null);
  const [failed, setFailed] = useState(false);
  const [saveState, setSaveState] = useState<SaveState>("saved");
  // Each finished save; "Saved" shows after one and fades, rather than
  // sitting on every note from the moment it opens.
  const [saves, setSaves] = useState(0);
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);

  /** The revision the editor's text was last in step with, and that text. */
  const revision = useRef(0);
  const base = useRef("");
  /** The text now, kept as it's typed: a save on the way out reads it after
   * the editor is gone. */
  const current = useRef("");
  /** Edits not yet saved, from the text a save in flight sends (or from
   * `base` when none is). */
  const unsaved = useRef(ChangeSet.empty(0));
  /** The edits a save in flight carries, from `base`. */
  const inFlight = useRef<ChangeSet | null>(null);
  const dirty = useRef(false);
  /** Another window saved since: fetch and fold in once nothing is in flight. */
  const behind = useRef(false);
  const chain = useRef<Promise<void>>(Promise.resolve());
  const saveTimer = useRef(0);
  const cursorTimer = useRef(0);

  const latest = useRef({ onOpenTitle, onChanged, onGone, onSaveFailed, placeholder });
  latest.current = { onOpenTitle, onChanged, onGone, onSaveFailed, placeholder };
  const say = useRef((text: string) => (onToast ?? onSaveFailed)(text));
  say.current = (text: string) => (onToast ?? onSaveFailed)(text);

  // Today's date as a note writes it, for the "Today's date" command.
  const [today, setToday] = useState<string | null>(null);
  useEffect(() => {
    api
      .notesTodayLabel()
      .then(setToday)
      .catch(() => {});
  }, []);

  /** Keeps images and puts them in the note at the cursor, one per line. */
  const addImages = useCallback(async (add: () => Promise<{ id: string }[]>) => {
    try {
      const kept = await add();
      const editor = view.current;
      if (editor && kept.length > 0) {
        insertBlock(editor, imageMarkdown(kept.map((image) => image.id)));
      }
    } catch (error) {
      say.current(String(error));
    }
  }, []);

  const pickImage = useCallback(async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({
      multiple: true,
      directory: false,
      filters: [{ name: t("notes.cmd-image"), extensions: IMAGE_EXTENSIONS }],
    }).catch(() => null);
    if (!picked) return;
    const paths = Array.isArray(picked) ? picked : [picked];
    await addImages(() => api.notesImageAddPaths(paths));
  }, [addImages, t]);

  /** The cursor's line, as a day plan: "Call dai 3pm" lands at 3pm today. */
  const addToPlans = useCallback(
    async (editor: EditorView) => {
      const words = lineWords(editor);
      if (!words) {
        say.current(t("notes.plan-empty"));
        return;
      }
      try {
        const [parsed, now] = await Promise.all([api.quickPlan(words, []), api.today()]);
        await api.savePlan({
          id: crypto.randomUUID(),
          date: parsed.date ?? now.nepali,
          title: (parsed.title || words).slice(0, 200),
          time: parsed.time,
          reminder: parsed.time ? (parsed.reminder ?? 0) : null,
          note: "",
          recurrence: parsed.recurrence,
          createdAt: new Date().toISOString(),
          done: [],
        });
        say.current(t("notes.plan-added").replace("{title}", parsed.title || words));
      } catch (error) {
        say.current(String(error));
      }
    },
    [t],
  );

  const commands: NoteCommand[] = useMemo(
    () =>
      noteCommands({
        t,
        today,
        pickImage: () => void pickImage(),
        addToPlans: (editor) => void addToPlans(editor),
      }),
    [t, today, pickImage, addToPlans],
  );
  const commandsRef = useRef(commands);
  commandsRef.current = commands;

  // Image files dropped on the window go into the open note.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let live = true;
    import("@tauri-apps/api/webview")
      .then(({ getCurrentWebview }) =>
        getCurrentWebview().onDragDropEvent((event) => {
          if (event.payload.type !== "drop" || !view.current) return;
          const paths = event.payload.paths.filter(isImagePath);
          if (paths.length > 0) void addImages(() => api.notesImageAddPaths(paths));
        }),
      )
      .then((stop) => {
        if (live) unlisten = stop;
        else stop();
      })
      .catch(() => {});
    return () => {
      live = false;
      unlisten?.();
    };
  }, [addImages]);

  useEffect(() => {
    let live = true;
    api
      .notesOpen(id)
      .then((note) => {
        if (!live) return;
        revision.current = note.revision;
        setOpened(note);
        setDoc(note);
      })
      .catch(() => live && setFailed(true));
    return () => {
      live = false;
    };
  }, [id]);

  /** Fetches what another window saved and folds it into the editor. Runs
   * in the chain, so never while a save is in flight. */
  const foldIn = useCallback(async () => {
    behind.current = false;
    const remote = await api.notesOpen(id).catch(() => null);
    if (!remote || remote.revision <= revision.current) return;
    const theirs = difference(base.current, cleanText(remote.body));
    const mine = unsaved.current;
    // Anything typed while the fetch was out is in `unsaved` already,
    // through the editor's own update.
    const editor = view.current;
    if (editor) {
      editor.dispatch({ changes: theirs.map(mine), annotations: remoteEdit.of(true) });
      current.current = editor.state.doc.toString();
    } else {
      const mineApplied = mine.apply(Text.of(base.current.split("\n")));
      current.current = theirs.map(mine).apply(mineApplied).toString();
    }
    unsaved.current = mine.map(theirs, true);
    base.current = cleanText(remote.body);
    revision.current = remote.revision;
    setDoc((open) => open && { ...open, linkedFrom: remote.linkedFrom, folderId: remote.folderId });
    if (!unsaved.current.empty) {
      dirty.current = true;
      setSaveState("saving");
      window.clearTimeout(saveTimer.current);
      saveTimer.current = window.setTimeout(() => void flushRef.current(), SAVE_AFTER_MS);
    } else if (dirty.current) {
      // A refused save whose text the other window had already saved:
      // nothing of this one's is left to save.
      dirty.current = false;
      setSaveState("saved");
    }
  }, [id]);

  /** Saves whatever is waiting, one save at a time and in order. */
  const flush = useCallback(() => {
    window.clearTimeout(saveTimer.current);
    chain.current = chain.current.then(async () => {
      if (dirty.current) {
        const body = current.current;
        inFlight.current = unsaved.current;
        unsaved.current = ChangeSet.empty(body.length);
        dirty.current = false;
        setSaveState("saving");
        try {
          const saved = await api.notesSave(id, body, revision.current);
          base.current = body;
          revision.current = Math.max(revision.current, saved.revision);
          inFlight.current = null;
          setSaveState(dirty.current ? "saving" : "saved");
          if (!dirty.current) setSaves((count) => count + 1);
          latest.current.onChanged();
        } catch (error) {
          // Back to unsaved, ahead of anything typed since.
          unsaved.current = (inFlight.current ?? ChangeSet.empty(body.length)).compose(
            unsaved.current,
          );
          inFlight.current = null;
          dirty.current = true;
          if (String(error).includes(CONFLICT)) {
            behind.current = true;
          } else {
            setSaveState("failed");
            latest.current.onSaveFailed(String(error));
            return;
          }
        }
      }
      if (behind.current) await foldIn();
    });
    return chain.current;
  }, [id, foldIn]);
  const flushRef = useRef(flush);
  flushRef.current = flush;

  // Another window saved this note: catch up. Its own saves come back here
  // too, with the revision it already has, and are passed over.
  useNotesChanged((change) => {
    if (change.id !== id) return;
    if (change.revision === null) {
      latest.current.onGone?.();
      return;
    }
    if (change.revision > revision.current) {
      behind.current = true;
      void flush();
    }
  });

  // The editor, made once the note has loaded. Its find bar's words are the
  // language it opened in; `addImages` never changes.
  // biome-ignore lint/correctness/useExhaustiveDependencies: made once per note, not again when the language changes
  useEffect(() => {
    const doc = opened;
    if (!doc || !host.current) return;
    // Cleaned as it opens, as a paste would be: a note pasted in before
    // this existed may carry what stops its Markdown being recognised.
    const body = cleanText(doc.body);
    base.current = body;
    current.current = body;
    unsaved.current = ChangeSet.empty(body.length);
    const lines = body.split("\n");
    const start =
      line !== undefined && line < lines.length
        ? lines.slice(0, line + 1).reduce((at, text) => at + text.length + 1, -1)
        : Math.min(doc.cursor ?? body.length, body.length);
    const editor = new EditorView({
      parent: host.current,
      state: EditorState.create({
        doc: body,
        selection: { anchor: start },
        extensions: editorExtensions({
          doc: body,
          cursor: doc.cursor,
          placeholder: latest.current.placeholder,
          onChange: (text, changes) => {
            current.current = text;
            unsaved.current = unsaved.current.compose(changes);
            dirty.current = true;
            setSaveState("saving");
            window.clearTimeout(saveTimer.current);
            saveTimer.current = window.setTimeout(() => void flushRef.current(), SAVE_AFTER_MS);
          },
          onCursor: (pos) => {
            window.clearTimeout(cursorTimer.current);
            cursorTimer.current = window.setTimeout(
              () => void api.notesRememberCursor(id, pos).catch(() => {}),
              CURSOR_AFTER_MS,
            );
          },
          onLink: (title) => {
            void flushRef.current().then(() => latest.current.onOpenTitle(title));
          },
          nepali: {
            transliterate: (word, before) => api.notesTransliterate(word, true, before),
            choices: (typed) => api.typingChoices(typed, true),
            remember: (typed, spelling) =>
              void api.typingRemember(typed, spelling, true).catch(() => {}),
          },
          dueWords: (word) => api.notesDueWords(word),
          slash: () => slashCommands(commandsRef.current),
          loadImage,
          onImages: (files) =>
            void addImages(async () => {
              const kept = [];
              for (const file of files) {
                kept.push(await api.notesImageAdd(new Uint8Array(await file.arrayBuffer())));
              }
              return kept;
            }),
          openUrl: (url) => void openExternalLink(url),
          phrases: findPhrases(t),
        }),
      }),
    });
    view.current = editor;
    editor.dispatch({ effects: EditorView.scrollIntoView(start, { y: "center" }) });
    if (focus) editor.focus();
    return () => {
      void flushRef.current();
      window.clearTimeout(cursorTimer.current);
      editor.destroy();
      view.current = null;
    };
  }, [opened, id, focus, line]);

  // A save on the way out of the window, too: a closed sticky or a hidden
  // window may never unmount.
  useEffect(() => {
    const save = () => void flushRef.current();
    window.addEventListener("blur", save);
    window.addEventListener("beforeunload", save);
    return () => {
      window.removeEventListener("blur", save);
      window.removeEventListener("beforeunload", save);
    };
  }, []);

  /** Asks the shell to change the note (ticked items out, say), then shows
   * what it saved. */
  const changeOnDisk = useCallback(
    async (change: (revision: number) => Promise<unknown>) => {
      await flush();
      await change(revision.current);
      behind.current = true;
      await flush();
    },
    [flush],
  );

  return { host, view, doc, setDoc, failed, saveState, saves, flush, changeOnDisk, commands };
}

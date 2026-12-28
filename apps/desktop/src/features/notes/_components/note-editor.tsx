import { startCompletion } from "@codemirror/autocomplete";
import { useCallback, useEffect, useState } from "react";
import { Icon } from "../../../shared/components/icon";
import { Menu, MenuItem } from "../../../shared/components/menu";
import type { Toast } from "../../../shared/components/toast";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { track } from "../../../shared/lib/usage";
import type { NoteFolder } from "../../../types/api/NoteFolder";
import { sinkTicked } from "../_lib/editor-format";
import { setNepali } from "../_lib/editor-nepali";
import { TOOLBAR } from "../_lib/note-commands";
import { useNoteEditing } from "../_lib/use-note-editing";
import { NepaliToggle } from "./nepali-toggle";
import { type RemindChoice, ReminderChips, RemindMenu } from "./note-reminders";

/**
 * One note, being edited, in the popover or the Notes window: its own bar
 * (saved, pin, ⋯), the text, what links here, and the format bar. Saving and
 * keeping up with other windows is `useNoteEditing`'s.
 */
export function NoteEditor({
  id,
  pinned,
  folders,
  folderName,
  inWindow = false,
  line,
  onOpenTitle,
  onChanged,
  onClosed,
  onToast,
}: {
  id: string;
  pinned: boolean;
  folders: NoteFolder[];
  folderName: (folder: NoteFolder | undefined) => string;
  /** In the Notes window: no "Open in window" in ⋯. */
  inWindow?: boolean;
  /** Open at this line (from 0): an item picked in Tasks. */
  line?: number;
  onOpenTitle: (title: string) => void;
  onChanged: () => void;
  onClosed: () => void;
  onToast: (toast: Toast) => void;
}) {
  const { t } = useSettings();
  const [nepali, setNepaliState] = useState(false);
  const [menu, setMenu] = useState(false);
  const [remind, setRemind] = useState<{ line: string | null } | null>(null);
  const [isPinned, setPinned] = useState(pinned);
  // Opened before the list loaded (from another window, or `?open=`), the
  // note's pin arrives a moment later.
  useEffect(() => setPinned(pinned), [pinned]);
  const [stuck, setStuck] = useState(false);
  const { host, view, doc, setDoc, failed, saveState, saves, flush, changeOnDisk, commands } =
    useNoteEditing({
      id,
      placeholder: t("notes.placeholder"),
      line,
      onOpenTitle,
      onChanged,
      onGone: onClosed,
      onSaveFailed: (text) => onToast({ text }),
      onToast: (text) => onToast({ text }),
    });

  const openMenu = () => {
    setMenu((open) => !open);
    // Whether it's on the desktop, to offer the right one of stick or unstick.
    void api
      .notesSticky(id)
      .then((sticky) => setStuck(sticky !== null))
      .catch(() => {});
  };

  const toggleNepali = () => {
    const next = !nepali;
    setNepaliState(next);
    view.current?.dispatch({ effects: setNepali.of(next) });
    view.current?.focus();
  };

  const togglePin = useCallback(async () => {
    const next = !isPinned;
    setPinned(next);
    await api.notesPin(id, next).catch(() => setPinned(!next));
    onChanged();
  }, [id, isPinned, onChanged]);

  const moveTo = async (folderId: string) => {
    setMenu(false);
    await flush();
    await api.notesMove(id, folderId);
    setDoc((current) => current && { ...current, folderId });
    onChanged();
    const target = folders.find((item) => item.id === folderId);
    onToast({ text: t("notes.moved").replace("{folder}", folderName(target)) });
  };

  const copy = async () => {
    setMenu(false);
    await flush();
    const text = await api.notesAsText(id);
    await navigator.clipboard.writeText(text).catch(() => {});
    onToast({ text: t("notes.copied") });
  };

  /** Saves the note as a Markdown file, its pictures in a folder beside it. */
  const exportNote = async () => {
    setMenu(false);
    await flush();
    const { save } = await import("@tauri-apps/plugin-dialog");
    const title = view.current?.state.doc
      .line(1)
      .text.replace(/^#+\s*/, "")
      .trim();
    const path = await save({
      defaultPath: `${(title || t("notes.untitled")).replace(/[\\/:*?"<>|]/g, " ").slice(0, 80)}.md`,
      filters: [{ name: "Markdown", extensions: ["md"] }],
    });
    if (!path) return;
    try {
      await api.notesExport(id, path);
      track("action.notes-export");
      onToast({ text: t("notes.exported") });
    } catch (error) {
      onToast({ text: String(error) });
    }
  };

  /** Every note, as Markdown files in a folder for each notes folder. */
  const exportAll = async () => {
    setMenu(false);
    await flush();
    const { open } = await import("@tauri-apps/plugin-dialog");
    const dir = await open({ directory: true, multiple: false, title: t("notes.export-all") });
    if (typeof dir !== "string") return;
    try {
      const count = await api.notesExportAll(dir);
      track("action.notes-export");
      onToast({ text: t("notes.exported-all").replace("{count}", String(count)) });
    } catch (error) {
      onToast({ text: String(error) });
    }
  };

  const removeTicked = async () => {
    setMenu(false);
    try {
      await changeOnDisk((revision) => api.notesRemoveTicked(id, revision));
      onChanged();
      onToast({ text: t("notes.removed-ticked") });
    } catch (error) {
      onToast({ text: String(error) });
    }
  };

  const openInWindow = async () => {
    setMenu(false);
    await flush();
    track("action.notes-window-open");
    await api.notesOpenWindow(id).catch((error) => onToast({ text: String(error) }));
  };

  const stick = async () => {
    setMenu(false);
    await flush();
    try {
      if (stuck) {
        await api.notesUnstick(id);
        onToast({ text: t("notes.unstuck") });
      } else {
        await api.notesStick(id);
        track("action.note-stick");
      }
    } catch (error) {
      onToast({ text: String(error) });
    }
  };

  const trash = async () => {
    setMenu(false);
    await flush();
    await api.notesTrash(id);
    onClosed();
    onToast({
      text: t("notes.trashed"),
      action: { label: t("notes.undo"), run: () => void api.notesRestore(id).then(onChanged) },
    });
  };

  /** Opens "Remind me", offering the line the cursor is on when it has
   * words and isn't the title. */
  const openRemind = () => {
    if (remind) {
      setRemind(null);
      return;
    }
    const editor = view.current;
    let line: string | null = null;
    if (editor) {
      const at = editor.state.doc.lineAt(editor.state.selection.main.head);
      const words = at.text
        .replace(/^\s*(?:[-*+]\s+)?(?:\[[ xX]\]\s*)?(?:\d+[.)]\s+)?(?:#{1,6}\s+)?/, "")
        .trim();
      if (at.number > 1 && words) line = words;
    }
    setMenu(false);
    setRemind({ line });
  };

  const reloadReminders = async () => {
    const fresh = await api.notesOpen(id).catch(() => null);
    if (fresh) setDoc((current) => current && { ...current, reminders: fresh.reminders });
    onChanged();
  };

  const addReminder = async (choice: RemindChoice) => {
    setRemind(null);
    try {
      await api.notesReminderAdd(id, choice);
      track("action.note-remind");
      await reloadReminders();
      onToast({ text: t("notes.remind-added") });
    } catch (error) {
      onToast({ text: String(error) });
    }
  };

  const removeReminder = async (reminderId: string) => {
    await api.notesReminderRemove(reminderId).catch(() => {});
    await reloadReminders();
  };

  const sinkDone = () => {
    setMenu(false);
    const editor = view.current;
    if (!editor) return;
    onToast({ text: sinkTicked(editor) ? t("notes.sunk-ticked") : t("notes.nothing-ticked") });
  };

  const tools = TOOLBAR.map((toolId) => commands.find((command) => command.id === toolId)).filter(
    (command) => command?.icon !== undefined,
  ) as (typeof commands)[number][];

  /** Everything else a note can hold: the slash menu, opened from a button
   * for anyone who doesn't know to type `/`. */
  const openInsert = () => {
    const editor = view.current;
    if (!editor) return;
    const { head } = editor.state.selection.main;
    const line = editor.state.doc.lineAt(head);
    const before = editor.state.sliceDoc(line.from, head);
    const insert = before === "" || /\s$/.test(before) ? "/" : " /";
    editor.dispatch({
      changes: { from: head, insert },
      selection: { anchor: head + insert.length },
    });
    editor.focus();
    startCompletion(editor);
  };

  if (failed) {
    return (
      <p className="px-2 py-8 text-center text-[12px] text-text-muted">{t("notes.open-failed")}</p>
    );
  }

  return (
    <div className="notes-editor">
      {/* The note's own bar, in the screen rather than the app's header:
          whether it's saved, pin, and the rest in ⋯. */}
      <div className="notes-editor__bar">
        {(saveState !== "saved" || saves > 0) && (
          <span key={`${saveState}-${saves}`} className={`notes-save-state is-${saveState}`}>
            {saveState === "saving"
              ? t("notes.saving")
              : saveState === "failed"
                ? t("notes.save-failed")
                : t("notes.saved")}
          </span>
        )}
        <span className="flex-1" />
        {/* A star beside the bell rather than a word over the title: the
            page stays the note's. A star, not a pin: the pin up in the app's
            header keeps the window open. Filled and gilt while starred. */}
        <button
          type="button"
          onClick={() => void togglePin()}
          aria-pressed={isPinned}
          aria-label={isPinned ? t("notes.unpin") : t("notes.pin")}
          title={isPinned ? t("notes.unpin") : t("notes.pin")}
          className="icon-btn notes-pin"
        >
          <Icon name={isPinned ? "starFill" : "star"} className="size-3.5" />
        </button>
        <button
          type="button"
          className="icon-btn"
          aria-label={t("notes.remind-me")}
          title={t("notes.remind-me")}
          aria-expanded={remind !== null}
          onMouseDown={(event) => event.preventDefault()}
          onClick={openRemind}
        >
          <Icon name="bell" className="size-3.5" />
        </button>
        {/* Out in the open, not only in ⋯: a note that outgrows the popover
            is one click from a window of its own. */}
        {!inWindow && (
          <button
            type="button"
            className="icon-btn"
            aria-label={t("notes.open-in-window")}
            title={t("notes.open-in-window")}
            onClick={() => void openInWindow()}
          >
            <Icon name="expand" className="size-3.5" />
          </button>
        )}
        <button
          type="button"
          className="icon-btn"
          aria-label={t("notes.more")}
          title={t("notes.more")}
          aria-expanded={menu}
          onClick={openMenu}
        >
          <Icon name="ellipsis" className="size-3.5" />
        </button>
      </div>
      {menu && (
        <Menu onClose={() => setMenu(false)}>
          <p className="notes-menu__label">{t("notes.move-to")}</p>
          {folders.map((item) => (
            <MenuItem
              key={item.id}
              label={folderName(item)}
              checked={doc?.folderId === item.id}
              onClick={() => void moveTo(item.id)}
            />
          ))}
          <div className="notes-menu__divider" />
          <MenuItem
            label={stuck ? t("notes.unstick") : t("notes.stick")}
            onClick={() => void stick()}
          />
          <div className="notes-menu__divider" />
          <MenuItem label={t("notes.copy-text")} onClick={() => void copy()} />
          <MenuItem label={t("notes.export")} onClick={() => void exportNote()} />
          <MenuItem label={t("notes.export-all")} onClick={() => void exportAll()} />
          <div className="notes-menu__divider" />
          <MenuItem label={t("notes.sink-ticked")} onClick={sinkDone} />
          <MenuItem label={t("notes.remove-ticked")} onClick={() => void removeTicked()} />
          <MenuItem label={t("notes.trash")} danger onClick={() => void trash()} />
        </Menu>
      )}

      {remind && (
        <RemindMenu
          line={remind.line}
          onPick={(choice) => void addReminder(choice)}
          onClose={() => setRemind(null)}
        />
      )}
      {doc && (
        <ReminderChips reminders={doc.reminders} onRemove={(rid) => void removeReminder(rid)} />
      )}

      <div ref={host} className="notes-editor__body" />

      {doc && doc.linkedFrom.length > 0 && (
        <section className="notes-backlinks">
          <h3 className="notes-group-label">{t("notes.linked-from")}</h3>
          {doc.linkedFrom.map((link) => (
            <button
              type="button"
              key={link.id}
              className="notes-backlink"
              onClick={() => void flush().then(() => onOpenTitle(link.title))}
            >
              <span className="block truncate text-[12.5px] font-semibold">{link.title}</span>
              <span className="block truncate text-[11.5px] text-text-secondary">{link.line}</span>
            </button>
          ))}
        </section>
      )}

      <div className="notes-format" role="toolbar" aria-label={t("notes.format")}>
        {tools.map((tool) => (
          <button
            type="button"
            key={tool.id}
            // Keep the editor's selection: act on it, don't blur it.
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => view.current && tool.run(view.current)}
            aria-label={tool.label}
            title={tool.hint.startsWith("⌘") ? `${tool.label} (${tool.hint})` : tool.label}
            className="notes-format__btn"
          >
            {tool.icon && <Icon name={tool.icon} className="size-3.5" />}
          </button>
        ))}
        <button
          type="button"
          onMouseDown={(event) => event.preventDefault()}
          onClick={openInsert}
          aria-label={t("notes.insert")}
          title={`${t("notes.insert")} (/)`}
          className="notes-format__btn"
        >
          <Icon name="plus" className="size-3.5" />
        </button>
        <span className="flex-1" />
        <NepaliToggle on={nepali} onToggle={toggleNepali} />
      </div>
    </div>
  );
}

import { useCallback, useEffect, useState } from "react";
import { Icon, type IconName } from "../../../shared/components/icon";
import { Menu, MenuItem } from "../../../shared/components/menu";
import type { Toast } from "../../../shared/components/toast";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { track } from "../../../shared/lib/usage";
import type { NoteFolder } from "../../../types/api/NoteFolder";
import { formatBold, formatChecklist, formatHeading, formatLink, setNepali } from "../_lib/editor";
import { useNoteEditing } from "../_lib/use-note-editing";
import { NepaliToggle } from "./nepali-toggle";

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
  onOpenTitle: (title: string) => void;
  onChanged: () => void;
  onClosed: () => void;
  onToast: (toast: Toast) => void;
}) {
  const { t } = useSettings();
  const [nepali, setNepaliState] = useState(false);
  const [menu, setMenu] = useState(false);
  const [isPinned, setPinned] = useState(pinned);
  // Opened before the list loaded (from another window, or `?open=`), the
  // note's pin arrives a moment later.
  useEffect(() => setPinned(pinned), [pinned]);
  const [stuck, setStuck] = useState(false);
  const { host, view, doc, setDoc, failed, saveState, saves, flush, changeOnDisk } = useNoteEditing(
    {
      id,
      placeholder: t("notes.placeholder"),
      onOpenTitle,
      onChanged,
      onGone: onClosed,
      onSaveFailed: (text) => onToast({ text }),
    },
  );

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

  const tools: { icon: IconName; label: string; run: () => void }[] = [
    {
      icon: "heading",
      label: t("notes.format-heading"),
      run: () => view.current && formatHeading(view.current),
    },
    {
      icon: "bold",
      label: t("notes.format-bold"),
      run: () => view.current && formatBold(view.current),
    },
    {
      icon: "checklist",
      label: t("notes.format-checklist"),
      run: () => view.current && formatChecklist(view.current),
    },
    {
      icon: "link",
      label: t("notes.format-link"),
      run: () => view.current && formatLink(view.current),
    },
  ];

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
        <button
          type="button"
          onClick={() => void togglePin()}
          aria-pressed={isPinned}
          className="notes-pin-chip"
        >
          {isPinned && <Icon name="pinFill" className="size-2.5" />}
          {isPinned ? t("notes.pinned-one") : t("notes.pin")}
        </button>
        <span className="flex-1" />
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
          <MenuItem label={t("notes.remove-ticked")} onClick={() => void removeTicked()} />
          <MenuItem label={t("notes.trash")} danger onClick={() => void trash()} />
        </Menu>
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
            key={tool.label}
            // Keep the editor's selection: act on it, don't blur it.
            onMouseDown={(event) => event.preventDefault()}
            onClick={tool.run}
            aria-label={tool.label}
            title={tool.label}
            className="notes-format__btn"
          >
            <Icon name={tool.icon} className="size-3.5" />
          </button>
        ))}
        <span className="flex-1" />
        <NepaliToggle on={nepali} onToggle={toggleNepali} />
      </div>
    </div>
  );
}

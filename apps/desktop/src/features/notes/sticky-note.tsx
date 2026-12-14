import { useCallback, useEffect, useMemo, useState } from "react";
import useSWR from "swr";
import { Icon } from "../../shared/components/icon";
import { type Toast, ToastBar } from "../../shared/components/toast";
import { useSettings } from "../../shared/context/settings-context";
import { api } from "../../shared/lib/ipc";
import type { NoteSticky } from "../../types/api/NoteSticky";
import { useNoteEditing, useNotesChanged } from "./_lib/use-note-editing";

/** The strip colours, in the order a click goes round them. */
const COLORS = ["gold", "green", "violet", "blue", "coral"] as const;

/**
 * A note stuck to the desktop: a small frameless window with the note in it,
 * edited in place. The same note as in Notes, kept in step with it.
 *
 * Its bar is the handle to drag it by; double-click folds it to the bar.
 * Pin keeps it above other windows; the dot changes its colour; the arrow
 * opens it in the Notes window; × takes it off the desktop (the note stays).
 */
export function StickyNote() {
  const { t } = useSettings();
  const id = useMemo(() => new URLSearchParams(window.location.search).get("note") ?? "", []);
  const [sticky, setSticky] = useState<NoteSticky | null>(null);
  const [toast, setToast] = useState<Toast | null>(null);
  const { data: list, mutate } = useSWR("notes-list", () => api.notesList());
  useNotesChanged(() => void mutate());
  const title = list?.notes.find((note) => note.id === id)?.title || t("notes.untitled");

  useEffect(() => {
    void api
      .notesSticky(id)
      .then(setSticky)
      .catch(() => {});
  }, [id]);

  const { host, failed, saveState, flush } = useNoteEditing({
    id,
    placeholder: t("notes.placeholder"),
    focus: false,
    onOpenTitle: (linked) => {
      const wanted = linked.trim().toLocaleLowerCase();
      const found = list?.notes.find((note) => note.title.trim().toLocaleLowerCase() === wanted);
      void api.notesOpenWindow(found?.id);
    },
    onChanged: () => void mutate(),
    onSaveFailed: (text) => setToast({ text }),
  });

  const update = useCallback(
    (change: { onTop?: boolean; collapsed?: boolean; color?: string }) => {
      void api
        .notesStickyUpdate(id, change)
        .then(setSticky)
        .catch((error) => setToast({ text: String(error) }));
    },
    [id],
  );

  const fold = () => sticky && update({ collapsed: !sticky.collapsed });
  const nextColor = () => {
    const at = COLORS.indexOf((sticky?.color ?? "gold") as (typeof COLORS)[number]);
    update({ color: COLORS[(at + 1) % COLORS.length] });
  };
  const close = async () => {
    await flush();
    await api.notesUnstick(id);
  };
  const openInWindow = async () => {
    await flush();
    await api.notesOpenWindow(id);
  };

  const folded = sticky?.collapsed ?? false;

  return (
    <div className={`sticky-note is-${sticky?.color ?? "gold"}${folded ? " is-folded" : ""}`}>
      {/* The whole bar drags the window; its buttons stay buttons. Double
          click folds it, as the fold button does from the keyboard. */}
      {/* biome-ignore lint/a11y/noStaticElementInteractions: a pointer shortcut for the fold button beside it */}
      <div className="sticky-note__bar" data-tauri-drag-region onDoubleClick={fold}>
        <button
          type="button"
          className="sticky-note__dot"
          onClick={nextColor}
          aria-label={t("notes.sticky-color")}
          title={t("notes.sticky-color")}
        />
        <span className="sticky-note__title" data-tauri-drag-region>
          {title}
        </span>
        {saveState === "failed" && (
          <span className="notes-save-state is-failed">{t("notes.save-failed")}</span>
        )}
        <button
          type="button"
          className="sticky-note__btn"
          aria-pressed={sticky?.onTop ?? true}
          onClick={() => sticky && update({ onTop: !sticky.onTop })}
          aria-label={t("notes.sticky-on-top")}
          title={t("notes.sticky-on-top")}
        >
          <Icon name={sticky?.onTop === false ? "pin" : "pinFill"} className="size-3" />
        </button>
        <button
          type="button"
          className="sticky-note__btn"
          onClick={() => void openInWindow()}
          aria-label={t("notes.open-in-window")}
          title={t("notes.open-in-window")}
        >
          <Icon name="expand" className="size-3" />
        </button>
        <button
          type="button"
          className="sticky-note__btn"
          onClick={fold}
          aria-label={folded ? t("notes.sticky-unfold") : t("notes.sticky-fold")}
          title={folded ? t("notes.sticky-unfold") : t("notes.sticky-fold")}
        >
          <Icon name={folded ? "chevronDown" : "chevronUp"} className="size-3" />
        </button>
        <button
          type="button"
          className="sticky-note__btn"
          onClick={() => void close()}
          aria-label={t("notes.unstick")}
          title={t("notes.unstick")}
        >
          <Icon name="close" className="size-3" />
        </button>
      </div>
      {failed ? (
        <p className="px-3 py-4 text-[12px] text-text-muted">{t("notes.open-failed")}</p>
      ) : (
        <div ref={host} className="sticky-note__body" hidden={folded} />
      )}
      {!folded && (
        <button
          type="button"
          className="sticky-note__grip"
          aria-label={t("notes.sticky-resize")}
          onMouseDown={(event) => {
            event.preventDefault();
            void import("@tauri-apps/api/window").then(({ getCurrentWindow }) =>
              getCurrentWindow().startResizeDragging("SouthEast"),
            );
          }}
        />
      )}
      <ToastBar toast={toast} onDone={() => setToast(null)} />
    </div>
  );
}

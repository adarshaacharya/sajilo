import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import useSWR from "swr";
import { Icon, type IconName } from "../../shared/components/icon";
import { Menu, MenuItem } from "../../shared/components/menu";
import { type Toast, ToastBar } from "../../shared/components/toast";
import { useSettings } from "../../shared/context/settings-context";
import { api } from "../../shared/lib/ipc";
import { track } from "../../shared/lib/usage";
import type { NoteFolder } from "../../types/api/NoteFolder";
import { FolderNameInput } from "./_components/folder-name-input";
import { NoteEditor } from "./_components/note-editor";
import { groupNotes, NoteRow, rowFolder, TagChips, tagsOf, withTag } from "./_components/note-list";
import { NoteSearch } from "./_components/note-search";
import { NoteTasks, useNoteTasks } from "./_components/note-tasks";
import { NoteTrash } from "./_components/note-trash";
import { type DropTarget, NoteDragProvider, NoteGroupRows, useNoteDrop } from "./_lib/note-drag";
import { useFolderEditing } from "./_lib/use-folder-editing";
import { useNotesChanged } from "./_lib/use-note-editing";

/** Sent by the shell when "Open in window" names a note; see
 * `commands::note_windows::notes_open_window`. */
const OPEN_IN_WINDOW = "sajilo://notes-window-open";

const isMac = navigator.userAgent.includes("Macintosh");

/**
 * Notes in a window of its own, for writing more than the popover fits:
 * folders down the side, the list beside them, the note open on the right.
 * The same notes and the same editor as the popover; a change in either (or
 * in a sticky) shows in the other at once.
 *
 * Keyboard: ⌘/Ctrl+N a new note, ⌘/Ctrl+K or ⌘/Ctrl+F search.
 */
export function NotesWindow() {
  const { t } = useSettings();
  const { data: list, mutate } = useSWR("notes-list", () => api.notesList());
  const [open, setOpen] = useState<string | null>(() =>
    new URLSearchParams(window.location.search).get("open"),
  );
  const [folder, setFolder] = useState("all");
  const [view, setView] = useState<"notes" | "tasks" | "trash">("notes");
  /** The line to open the note at: an item picked in Tasks. */
  const [openLine, setOpenLine] = useState<number | undefined>(undefined);
  const { tasks } = useNoteTasks();
  const [searching, setSearching] = useState(false);
  const [toast, setToast] = useState<Toast | null>(null);

  const refresh = useCallback(() => void mutate(), [mutate]);
  useNotesChanged(refresh);
  const {
    naming,
    setNaming,
    save: saveFolder,
    remove: removeFolder,
  } = useFolderEditing({
    folder,
    onFolder: (id) => {
      setView("notes");
      setFolder(id);
    },
    onChanged: refresh,
    onToast: setToast,
  });

  // A note sent here from elsewhere must show in the list beside it: if the
  // folder being looked at doesn't hold it, step back to All.
  const reveal = useRef(true);
  useEffect(() => {
    if (!reveal.current || !open || !list) return;
    reveal.current = false;
    const note = list.notes.find((item) => item.id === open);
    if (note && folder !== "all" && note.folderId !== folder) setFolder("all");
  }, [open, list, folder]);

  // "Open in window" from the popover or a sticky, with this one already up.
  useEffect(() => {
    let stop: (() => void) | undefined;
    let live = true;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<string>(OPEN_IN_WINDOW, (event) => {
          setView("notes");
          reveal.current = true;
          setOpen(event.payload);
        }),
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

  const folders = list?.folders ?? [];
  const folderName = useCallback(
    (item: NoteFolder | undefined) =>
      item ? (item.role === "daily" ? t("notes.daily") : item.name) : t("notes.all"),
    [t],
  );
  const [tag, setTag] = useState<string | null>(null);
  const inFolder = useMemo(
    () => (list?.notes ?? []).filter((note) => folder === "all" || note.folderId === folder),
    [list, folder],
  );
  const notes = useMemo(() => withTag(inFolder, tag), [inFolder, tag]);
  const groups = groupNotes(notes, t("notes.pinned"));
  const current = open ? list?.notes.find((note) => note.id === open) : undefined;

  // Nothing picked yet: the newest note in view, so the window never opens
  // on an empty pane when there's something to show.
  useEffect(() => {
    if (view === "notes" && !open && notes.length > 0) setOpen(notes[0]?.id ?? null);
  }, [view, open, notes]);

  const newNote = useCallback(
    async (body?: string) => {
      const target =
        folders.find((item) => item.id === folder) ??
        folders.find((item) => item.role === "user") ??
        folders[0];
      if (!target) return;
      const id = await api.notesCreate(target.id, body);
      track("action.note-create");
      await mutate();
      setSearching(false);
      setView("notes");
      setOpen(id);
    },
    [folders, folder, mutate],
  );

  const openTitle = useCallback(
    async (title: string) => {
      const wanted = title.trim().toLocaleLowerCase();
      const found = list?.notes.find((note) => note.title.trim().toLocaleLowerCase() === wanted);
      if (found) setOpen(found.id);
      else await newNote(`${title}\n`);
    },
    [list, newNote],
  );

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (!(isMac ? event.metaKey : event.ctrlKey) || event.altKey || event.shiftKey) return;
      const key = event.key.toLowerCase();
      if (key === "n") {
        event.preventDefault();
        void newNote();
      } else if (key === "k" || key === "f") {
        // In the note, ⌘K is "link" and ⌘F finds in the note; the notes
        // search is for outside the text.
        if ((event.target as HTMLElement | null)?.closest(".cm-editor")) return;
        event.preventDefault();
        setSearching(true);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [newNote]);

  const shortcut = (key: string) => (isMac ? `⌘${key}` : `Ctrl+${key}`);

  return (
    <NoteDragProvider onMoved={refresh} onToast={setToast}>
      <div className="notes-window">
        <nav className="notes-window__side" aria-label={t("notes.folders")}>
          <button type="button" className="notes-search-open" onClick={() => setSearching(true)}>
            <Icon name="search" className="size-3.5" />
            <span className="flex-1 text-left">{t("notes.search-placeholder")}</span>
            <kbd className="notes-kbd">{shortcut("K")}</kbd>
          </button>
          <SideItem
            icon="checklist"
            label={t("notes.tasks")}
            count={tasks?.length ?? 0}
            active={view === "tasks"}
            onClick={() => setView("tasks")}
          />
          <div className="notes-window__side-head">
            <p className="notes-group-label">{t("notes.folders")}</p>
            <button
              type="button"
              className="icon-btn"
              onClick={() => setNaming({ id: null, name: "" })}
              aria-label={t("notes.new-folder")}
              title={t("notes.new-folder")}
            >
              <Icon name="folderPlus" className="size-3.5" />
            </button>
          </div>
          <SideItem
            icon="notes"
            label={t("notes.all")}
            count={list?.notes.length ?? 0}
            active={view === "notes" && folder === "all"}
            onClick={() => {
              setView("notes");
              setFolder("all");
            }}
          />
          {folders.map((item) =>
            naming?.id === item.id ? (
              <FolderNameInput
                key={item.id}
                naming={naming}
                onName={(name) => setNaming((current) => current && { ...current, name })}
                onSave={() => void saveFolder()}
                onCancel={() => setNaming(null)}
                className="notes-window__side-input"
              />
            ) : (
              <SideItem
                key={item.id}
                icon={item.role === "daily" ? "calendar" : "folder"}
                label={folderName(item)}
                count={item.count}
                active={view === "notes" && folder === item.id}
                onClick={() => {
                  setView("notes");
                  setFolder(item.id);
                }}
                drop={{ kind: "folder", folderId: item.id, name: folderName(item) }}
                // The Daily folder is the day's notes': kept as it is.
                menu={
                  item.role === "daily"
                    ? undefined
                    : [
                        {
                          label: t("notes.rename"),
                          run: () => setNaming({ id: item.id, name: item.name }),
                        },
                        {
                          label: t("notes.delete-folder"),
                          danger: true,
                          run: () => void removeFolder(item.id),
                        },
                      ]
                }
              />
            ),
          )}
          {naming && naming.id === null && (
            <FolderNameInput
              naming={naming}
              onName={(name) => setNaming((current) => current && { ...current, name })}
              onSave={() => void saveFolder()}
              onCancel={() => setNaming(null)}
              className="notes-window__side-input"
            />
          )}
          <span className="flex-1" />
          <SideItem
            icon="trash"
            label={t("notes.trash-title")}
            count={list?.trashCount ?? 0}
            active={view === "trash"}
            onClick={() => setView("trash")}
            drop={{ kind: "trash" }}
          />
          <button
            type="button"
            className="notes-window__quick"
            onClick={() => void api.quickNoteOpen()}
            title={t("notes.quick-note")}
          >
            <Icon name="pencil" className="size-3.5" />
            {t("notes.quick-note")}
          </button>
        </nav>

        {view === "trash" ? (
          <section className="notes-window__wide">
            <NoteTrash onChanged={refresh} onToast={setToast} />
          </section>
        ) : (
          <>
            {view === "tasks" ? (
              <section className="notes-window__list" aria-label={t("notes.tasks")}>
                <div className="notes-window__list-head">
                  <span className="min-w-0 flex-1 truncate text-[13px] font-semibold">
                    {t("notes.tasks")}
                  </span>
                </div>
                <NoteTasks
                  folderName={(id) => {
                    const item = folders.find((one) => one.id === id);
                    return item ? folderName(item) : null;
                  }}
                  onOpen={(id, line) => {
                    setOpen(id);
                    setOpenLine(line);
                  }}
                  onToast={setToast}
                />
              </section>
            ) : (
              <section className="notes-window__list" aria-label={t("notes.all")}>
                <div className="notes-window__list-head">
                  <span className="min-w-0 flex-1 truncate text-[13px] font-semibold">
                    {folder === "all"
                      ? t("notes.all")
                      : folderName(folders.find((item) => item.id === folder))}
                  </span>
                  <button
                    type="button"
                    className="icon-btn"
                    onClick={() => void newNote()}
                    aria-label={t("notes.new-note")}
                    title={`${t("notes.new-note")} (${shortcut("N")})`}
                  >
                    <Icon name="compose" className="size-3.5" />
                  </button>
                </div>
                <TagChips tags={tagsOf(inFolder)} tag={tag} onTag={setTag} />
                {list && notes.length === 0 && (
                  <p className="px-2 py-8 text-center text-[12px] leading-relaxed text-text-muted">
                    {t("notes.empty-folder")}
                  </p>
                )}
                {groups.map((group) => (
                  <section key={group.key}>
                    <h3 className="notes-group-label">{group.label}</h3>
                    <NoteGroupRows group={group}>
                      {group.notes.map((note) => (
                        <li key={note.id}>
                          <NoteRow
                            note={note}
                            folder={
                              folder === "all"
                                ? rowFolder(folders, note.folderId, folderName)
                                : null
                            }
                            selected={note.id === open}
                            onOpen={() => setOpen(note.id)}
                            onChanged={refresh}
                            onToast={setToast}
                          />
                        </li>
                      ))}
                    </NoteGroupRows>
                  </section>
                ))}
              </section>
            )}
            <section className="notes-window__note">
              {open ? (
                <NoteEditor
                  key={view === "tasks" ? `${open}:${openLine}` : open}
                  id={open}
                  inWindow
                  line={view === "tasks" ? openLine : undefined}
                  pinned={current?.pinned ?? false}
                  folders={folders}
                  folderName={folderName}
                  onOpenTitle={openTitle}
                  onChanged={refresh}
                  onClosed={() => setOpen(null)}
                  onToast={setToast}
                />
              ) : (
                <p className="notes-window__empty">{t("notes.window-empty")}</p>
              )}
            </section>
          </>
        )}

        {searching && (
          <div className="notes-window__search">
            <NoteSearch
              notes={list?.notes ?? []}
              folders={folders}
              folderName={folderName}
              onOpen={(id) => {
                setSearching(false);
                setView("notes");
                setOpen(id);
              }}
              onCreate={(title) => void newNote(`${title}\n`)}
              onClose={() => setSearching(false)}
            />
          </div>
        )}
        <ToastBar toast={toast} onDone={() => setToast(null)} />
      </div>
    </NoteDragProvider>
  );
}

function SideItem({
  icon,
  label,
  count,
  active,
  onClick,
  menu,
  drop: target,
}: {
  icon: IconName;
  label: string;
  count: number;
  active: boolean;
  onClick: () => void;
  /** What ⋯ and a right-click offer, if anything. */
  menu?: { label: string; danger?: boolean; run: () => void }[];
  /** What a note dropped on this row does, if anything. */
  drop?: DropTarget;
}) {
  const { t } = useSettings();
  const [open, setOpen] = useState(false);
  const drop = useNoteDrop(target ?? null);
  return (
    <div className={`notes-window__side-row${menu ? " has-menu" : ""}`}>
      <button
        ref={drop.ref}
        type="button"
        className={`notes-window__side-item${
          drop.over ? (target?.kind === "trash" ? " is-drop is-trash" : " is-drop") : ""
        }`}
        aria-current={active || undefined}
        onClick={onClick}
        onContextMenu={(event) => {
          if (!menu) return;
          event.preventDefault();
          setOpen(true);
        }}
      >
        <Icon name={icon} className="size-3.5 shrink-0" />
        <span className="min-w-0 flex-1 truncate">{label}</span>
        {count > 0 && <span className="notes-chip__count">{count}</span>}
      </button>
      {menu && (
        <button
          type="button"
          className="notes-window__side-more icon-btn"
          aria-label={t("notes.more")}
          title={t("notes.more")}
          aria-expanded={open}
          onClick={() => setOpen((shown) => !shown)}
        >
          <Icon name="ellipsis" className="size-3" />
        </button>
      )}
      {open && menu && (
        <Menu onClose={() => setOpen(false)}>
          {menu.map((item) => (
            <MenuItem
              key={item.label}
              label={item.label}
              danger={item.danger}
              onClick={() => {
                setOpen(false);
                item.run();
              }}
            />
          ))}
        </Menu>
      )}
    </div>
  );
}

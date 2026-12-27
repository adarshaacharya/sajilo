import { useCallback, useEffect, useState } from "react";
import { useNavigate, useSearchParams } from "react-router";
import useSWR from "swr";
import { useHeaderInner } from "../../shared/components/header-slot";
import { type Toast, ToastBar } from "../../shared/components/toast";
import { useSettings } from "../../shared/context/settings-context";
import { api } from "../../shared/lib/ipc";
import { track } from "../../shared/lib/usage";
import type { NoteFolder } from "../../types/api/NoteFolder";
import { NoteEditor } from "./_components/note-editor";
import { NoteList } from "./_components/note-list";
import { NoteSearch } from "./_components/note-search";
import { NoteTasks, useNoteTasks } from "./_components/note-tasks";
import { NoteTrash } from "./_components/note-trash";
import { useNotesChanged } from "./_lib/use-note-editing";

/** The note open when Notes was left, so switching tabs and back returns to
 * it. A fresh start opens on the list; `?open=<id>` opens one note instead. */
let openInSession: string | null = null;
/** The folder picked in the list, for the same reason. */
let folderInSession = "all";

/**
 * Notes, in the popover. A list (a jot box that adds to today's note, folder
 * chips, notes grouped by when they were last edited) and one note open at a
 * time in an editor where Markdown reads as formatted text. Everything is
 * stored by the shell (`crate::notes`); this screen never works out a title,
 * a date or a search match itself.
 */
export function Notes() {
  const { t } = useSettings();
  const { data: list, mutate } = useSWR("notes-list", () => api.notesList());
  const [params] = useSearchParams();
  const [open, setOpenState] = useState<string | null>(params.get("open") ?? openInSession);
  const [folder, setFolderState] = useState(folderInSession);
  const [searching, setSearching] = useState(false);
  const [inTrash, setInTrash] = useState(false);
  // Up next on Today links here with `?tasks=1`, and with `open` and `line`
  // for the one item due, so Back lands on the list it belongs to.
  const [inTasks, setInTasks] = useState(params.get("tasks") === "1");
  /** The line to open the note at: an item picked in Tasks. */
  const [openLine, setOpenLine] = useState<number | undefined>(() => {
    const line = Number(params.get("line"));
    return params.has("line") && Number.isInteger(line) && line >= 0 ? line : undefined;
  });
  const { tasks } = useNoteTasks();
  const [toast, setToast] = useState<Toast | null>(null);
  const navigate = useNavigate();
  // A saved link is a note too, and its reminder leads here like any
  // note's. It opens on the Links page, where links live.
  const { data: links } = useSWR("links-list", () => api.linksList());
  const isLink = open !== null && (links?.links.some((link) => link.id === open) ?? false);

  const setOpen = useCallback((id: string | null) => {
    openInSession = id;
    setOpenState(id);
  }, []);
  const setFolder = (id: string) => {
    folderInSession = id;
    setFolderState(id);
  };

  useEffect(() => {
    if (!isLink || !open) return;
    setOpen(null);
    navigate(`/links?open=${encodeURIComponent(open)}`, { replace: true });
  }, [isLink, open, setOpen, navigate]);

  const folders = list?.folders ?? [];
  const current = open ? list?.notes.find((note) => note.id === open) : undefined;
  const folderName = useCallback(
    (item: NoteFolder | undefined) =>
      item ? (item.role === "daily" ? t("notes.daily") : item.name) : t("notes.all"),
    [t],
  );
  const openFolder = folders.find((item) => item.id === current?.folderId);

  const refresh = useCallback(() => void mutate(), [mutate]);
  // A note saved in the Notes window, a sticky or the quick note.
  useNotesChanged(refresh);
  const back = useCallback(() => {
    setOpen(null);
    refresh();
  }, [setOpen, refresh]);

  useHeaderInner(
    open
      ? {
          title: inTasks
            ? t("notes.tasks")
            : folder === "all"
              ? t("notes.all")
              : folderName(openFolder),
          onBack: back,
        }
      : inTrash
        ? { title: t("notes.trash-title"), onBack: () => setInTrash(false) }
        : inTasks
          ? { title: t("notes.tasks"), onBack: () => setInTasks(false) }
          : null,
  );

  /** A new note in the folder being looked at (or the first of the user's own). */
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
      setOpen(id);
    },
    [folders, folder, mutate, setOpen],
  );

  /** A `[[link]]` or search pick: the note by that title, made if there's none. */
  const openTitle = useCallback(
    async (title: string) => {
      const wanted = title.trim().toLocaleLowerCase();
      const found = list?.notes.find((note) => note.title.trim().toLocaleLowerCase() === wanted);
      if (found) setOpen(found.id);
      else await newNote(`${title}\n`);
    },
    [list, newNote, setOpen],
  );

  if (isLink) return null;

  if (open) {
    return (
      <>
        <NoteEditor
          key={open}
          id={open}
          line={inTasks ? openLine : undefined}
          pinned={current?.pinned ?? false}
          folders={folders}
          folderName={folderName}
          onOpenTitle={openTitle}
          onChanged={refresh}
          onClosed={back}
          onToast={setToast}
        />
        <ToastBar toast={toast} onDone={() => setToast(null)} />
      </>
    );
  }

  if (inTasks) {
    return (
      <>
        <NoteTasks
          folderName={(id) => {
            const item = folders.find((one) => one.id === id);
            return item ? folderName(item) : null;
          }}
          onOpen={(id, line) => {
            setOpenLine(line);
            setOpen(id);
          }}
          onToast={setToast}
        />
        <ToastBar toast={toast} onDone={() => setToast(null)} />
      </>
    );
  }

  if (inTrash) {
    return (
      <>
        <NoteTrash onChanged={refresh} onToast={setToast} />
        <ToastBar toast={toast} onDone={() => setToast(null)} />
      </>
    );
  }

  return (
    <>
      <NoteList
        list={list}
        folder={folder}
        folderName={folderName}
        onFolder={setFolder}
        onOpen={setOpen}
        onNew={() => void newNote()}
        onSearch={() => setSearching(true)}
        onTasks={() => setInTasks(true)}
        taskCount={tasks?.length ?? 0}
        onTrash={() => setInTrash(true)}
        onChanged={refresh}
        onToast={setToast}
      />
      {searching && (
        <NoteSearch
          notes={list?.notes ?? []}
          folders={folders}
          folderName={folderName}
          onOpen={(id) => {
            setSearching(false);
            setOpen(id);
          }}
          onCreate={(title) => void newNote(`${title}\n`)}
          onClose={() => setSearching(false)}
        />
      )}
      <ToastBar toast={toast} onDone={() => setToast(null)} />
    </>
  );
}

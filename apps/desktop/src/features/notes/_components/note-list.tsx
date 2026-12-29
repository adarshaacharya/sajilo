import { useState } from "react";
import { Icon } from "../../../shared/components/icon";
import { Menu, MenuItem } from "../../../shared/components/menu";
import type { Toast } from "../../../shared/components/toast";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { LIMITS } from "../../../shared/lib/limits";
import { track } from "../../../shared/lib/usage";
import type { NoteFolder } from "../../../types/api/NoteFolder";
import type { NoteSummary } from "../../../types/api/NoteSummary";
import type { NotesList } from "../../../types/api/NotesList";
import { shortenLinks } from "../_lib/link-label";
import { NoteDragProvider, NoteGroupRows, useNoteDrag, useNoteDrop } from "../_lib/note-drag";
import { useFolderEditing } from "../_lib/use-folder-editing";
import { FolderNameInput } from "./folder-name-input";
import { NepaliToggle } from "./nepali-toggle";
import { QuickNoteShortcut, QuickNoteShortcutChip } from "./quick-note-shortcut";

type FolderName = (folder: NoteFolder | undefined) => string;

/** A note's folder as its row shows it. */
export interface RowFolder {
  name: string;
  daily: boolean;
}

/** The folder a row names, or `null` for a note in none of them. */
export function rowFolder(
  folders: NoteFolder[],
  id: string,
  folderName: FolderName,
): RowFolder | null {
  const folder = folders.find((item) => item.id === id);
  return folder ? { name: folderName(folder), daily: folder.role === "daily" } : null;
}

/** Characters that end a word, when typing Nepali in English letters. */
const WORD_END = /[\s.,!?;:)]$/;

export function NoteList({
  list,
  folder,
  folderName,
  onFolder,
  onOpen,
  onNew,
  onSearch,
  onTasks,
  taskCount,
  onTrash,
  onChanged,
  onToast,
}: {
  list: NotesList | undefined;
  folder: string;
  folderName: FolderName;
  onFolder: (id: string) => void;
  onOpen: (id: string) => void;
  onNew: () => void;
  onSearch: () => void;
  onTasks: () => void;
  /** Open checklist items across the notes. */
  taskCount: number;
  onTrash: () => void;
  onChanged: () => void;
  onToast: (toast: Toast) => void;
}) {
  const { t } = useSettings();
  const [tag, setTag] = useState<string | null>(null);
  const inFolder = (list?.notes ?? []).filter(
    (note) => folder === "all" || note.folderId === folder,
  );
  const notes = withTag(inFolder, tag);
  const groups = groupNotes(notes, t("notes.pinned"));
  const showFolder = folder === "all";

  return (
    <NoteDragProvider onMoved={onChanged} onToast={onToast}>
      <div className="space-y-2">
        <JotBox onOpen={onOpen} onChanged={onChanged} onToast={onToast} />
        <div className="flex gap-1.5">
          <button type="button" onClick={onSearch} className="notes-search-open">
            <Icon name="search" className="size-3.5" />
            {t("notes.search-placeholder")}
          </button>
          <button
            type="button"
            onClick={() => {
              track("action.notes-window-open");
              void api.notesOpenWindow().catch((error) => onToast({ text: String(error) }));
            }}
            className="notes-trash-open"
            aria-label={t("notes.open-window")}
            title={t("notes.open-window")}
          >
            <Icon name="expand" className="size-3.5" />
          </button>
          <button
            type="button"
            onClick={onTasks}
            className="notes-trash-open"
            aria-label={t("notes.tasks")}
            title={t("notes.tasks")}
          >
            <Icon name="checklist" className="size-3.5" />
            {taskCount > 0 && <span className="notes-chip__count">{taskCount}</span>}
          </button>
          {/* Always here, so a deleted note is never hard to find again. */}
          <TrashButton count={list?.trashCount ?? 0} onOpen={onTrash} />
        </div>
        <FolderChips
          folders={list?.folders ?? []}
          total={list?.notes.length ?? 0}
          folder={folder}
          folderName={folderName}
          onFolder={onFolder}
          onChanged={onChanged}
          onToast={onToast}
        />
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
                      showFolder ? rowFolder(list?.folders ?? [], note.folderId, folderName) : null
                    }
                    onOpen={() => onOpen(note.id)}
                    onChanged={onChanged}
                    onToast={onToast}
                  />
                </li>
              ))}
            </NoteGroupRows>
          </section>
        ))}
        {/* Where a thumb or a pointer finds it, as in Apple Notes: at the foot,
          always in view however long the list. */}
        <div className="notes-new">
          <button type="button" onClick={onNew} className="notes-new__btn">
            <Icon name="compose" className="size-3.5" />
            {t("notes.new-note")}
          </button>
        </div>
      </div>
    </NoteDragProvider>
  );
}

/** Every tag the notes carry, most used first, then by name. */
export function tagsOf(notes: NoteSummary[]): string[] {
  const counts = new Map<string, number>();
  for (const note of notes) {
    for (const tag of note.tags) counts.set(tag, (counts.get(tag) ?? 0) + 1);
  }
  return [...counts]
    .sort(([a, countA], [b, countB]) => countB - countA || a.localeCompare(b))
    .map(([tag]) => tag);
}

/** The notes that carry `tag`, or all of them with none chosen. */
export function withTag(notes: NoteSummary[], tag: string | null): NoteSummary[] {
  if (!tag) return notes;
  const key = tag.toLocaleLowerCase();
  return notes.filter((note) => note.tags.some((one) => one.toLocaleLowerCase() === key));
}

/** The #tags in the list, as a row of filters under the folders. A tag no
 * note in view carries any more lets go of itself. */
export function TagChips({
  tags,
  tag,
  onTag,
}: {
  tags: string[];
  tag: string | null;
  onTag: (tag: string | null) => void;
}) {
  const { t } = useSettings();
  const shown = tag && !tags.includes(tag) ? [tag, ...tags] : tags;
  if (shown.length === 0) return null;
  return (
    <fieldset className="notes-tags" aria-label={t("notes.tags")}>
      {shown.map((one) => (
        <button
          type="button"
          key={one}
          className="notes-tag-chip"
          aria-pressed={tag === one}
          onClick={() => onTag(tag === one ? null : one)}
        >
          #{one}
        </button>
      ))}
    </fieldset>
  );
}

/** Pinned first, then under the heading of when each was last edited, in
 * the shell's order (newest first). */
export function groupNotes(notes: NoteSummary[], pinnedLabel: string) {
  const groups: { key: string; label: string; notes: NoteSummary[] }[] = [];
  const pinned = notes.filter((note) => note.pinned);
  if (pinned.length > 0) groups.push({ key: "pinned", label: pinnedLabel, notes: pinned });
  for (const note of notes) {
    if (note.pinned) continue;
    const last = groups.at(-1);
    if (last && last.key === note.group) last.notes.push(note);
    else groups.push({ key: note.group, label: note.groupLabel, notes: [note] });
  }
  return groups;
}

/** Time of day for a note edited today or yesterday; the list's heading
 * already says which. Older ones show only the heading. */
function editedAt(note: NoteSummary, language: string): string {
  if (note.group !== "today" && note.group !== "yesterday") return "";
  return new Date(note.updatedAt).toLocaleTimeString(language === "ne" ? "ne-NP" : "en-GB", {
    hour: "2-digit",
    minute: "2-digit",
  });
}

export function NoteRow({
  note,
  folder,
  selected = false,
  onOpen,
  onChanged,
  onToast,
}: {
  note: NoteSummary;
  /** The note's folder, shown where the list mixes folders; `null` inside one. */
  folder: RowFolder | null;
  /** The one open beside the list, in the Notes window. */
  selected?: boolean;
  onOpen: () => void;
  onChanged: () => void;
  onToast: (toast: Toast) => void;
}) {
  const { t, language } = useSettings();
  const [menu, setMenu] = useState(false);
  const title = note.title || t("notes.untitled");
  const drag = useNoteDrag(note);

  const trash = async () => {
    setMenu(false);
    await api.notesTrash(note.id);
    onChanged();
    onToast({
      text: t("notes.trashed"),
      action: {
        label: t("notes.undo"),
        run: () => void api.notesRestore(note.id).then(onChanged),
      },
    });
  };

  return (
    <div className="relative">
      <button
        ref={drag.ref}
        type="button"
        onClick={onOpen}
        onPointerDown={drag.onPointerDown}
        onContextMenu={(event) => {
          event.preventDefault();
          setMenu(true);
        }}
        className={`notes-row${drag.isDragging ? " is-lifted" : ""}`}
        style={drag.style}
        aria-current={selected || undefined}
      >
        <span className="flex items-baseline gap-2">
          {note.pinned && <Icon name="starFill" className="size-2.5 shrink-0 text-accent-mark" />}
          <span className="min-w-0 flex-1 truncate text-[13px] font-semibold">{title}</span>
          {note.nextReminder && (
            <span title={t("notes.has-reminder")} className="shrink-0 self-center">
              <Icon name="bell" className="size-2.5 text-accent-mark" />
            </span>
          )}
          <span className="shrink-0 text-[11px] text-text-muted tabular-nums">
            {editedAt(note, language)}
          </span>
        </span>
        <span className="mt-0.5 flex items-center gap-1.5">
          <span className="min-w-0 flex-1 truncate text-[12px] text-text-secondary">
            {note.preview ? shortenLinks(note.preview) : t("notes.no-text")}
          </span>
          {note.openTasks > 0 && (
            <span className="notes-badge" title={t("notes.open-tasks")}>
              ☐ {note.openTasks}
            </span>
          )}
        </span>
        {folder && (
          <span className="notes-row__folder">
            <Icon name={folder.daily ? "calendar" : "folder"} className="size-2.5 shrink-0" />
            <span className="min-w-0 truncate">{folder.name}</span>
          </span>
        )}
      </button>
      {menu && (
        <Menu onClose={() => setMenu(false)}>
          <MenuItem
            label={note.pinned ? t("notes.unpin") : t("notes.pin")}
            onClick={() => {
              setMenu(false);
              void api.notesPin(note.id, !note.pinned).then(onChanged);
            }}
          />
          <MenuItem label={t("notes.trash")} danger onClick={() => void trash()} />
        </Menu>
      )}
    </div>
  );
}

/** One line into today's note, under the time. With ने on, words typed in
 * English letters turn into Nepali as each one ends. */
function JotBox({
  onOpen,
  onChanged,
  onToast,
}: {
  onOpen: (id: string) => void;
  onChanged: () => void;
  onToast: (toast: Toast) => void;
}) {
  const { t } = useSettings();
  const [text, setText] = useState("");
  const [nepali, setNepali] = useState(false);
  const [busy, setBusy] = useState(false);
  const [choosingKeys, setChoosingKeys] = useState(false);

  const change = (value: string) => {
    setText(value);
    if (!nepali || !WORD_END.test(value)) return;
    api
      .notesTransliterate(value, false)
      .then((turned) => setText((current) => (current === value ? turned : current)))
      .catch(() => {});
  };

  const add = async () => {
    const value = text.trim();
    if (!value || busy) return;
    setBusy(true);
    try {
      const finished = nepali ? await api.notesTransliterate(value, true) : value;
      const id = await api.notesJot(finished);
      setText("");
      onChanged();
      onToast({
        text: t("notes.jotted"),
        action: { label: t("notes.open"), run: () => onOpen(id) },
      });
    } catch {
      onToast({ text: t("notes.save-failed") });
    } finally {
      setBusy(false);
    }
  };

  return (
    <>
      <div className={`notes-jot field-shell${text ? " is-active" : ""}`}>
        <Icon name="bolt" className="size-3 shrink-0 text-accent-mark" />
        <input
          type="text"
          value={text}
          maxLength={LIMITS.NOTE}
          onChange={(event) => change(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter" && !event.nativeEvent.isComposing) void add();
          }}
          placeholder={nepali ? t("notes.jot-placeholder-ne") : t("notes.jot-placeholder")}
          aria-label={t("notes.jot-placeholder")}
          className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-text-muted"
        />
        {!text && (
          <QuickNoteShortcutChip
            open={choosingKeys}
            onToggle={() => setChoosingKeys((open) => !open)}
          />
        )}
        <NepaliToggle on={nepali} onToggle={() => setNepali((on) => !on)} />
        {text.trim() && (
          <button
            type="button"
            onClick={() => void add()}
            className="notes-jot__add"
            disabled={busy}
          >
            {t("notes.add")}
          </button>
        )}
      </div>
      {choosingKeys && <QuickNoteShortcut />}
    </>
  );
}

function FolderChips({
  folders,
  total,
  folder,
  folderName,
  onFolder,
  onChanged,
  onToast,
}: {
  folders: NoteFolder[];
  total: number;
  folder: string;
  folderName: FolderName;
  onFolder: (id: string) => void;
  onChanged: () => void;
  onToast: (toast: Toast) => void;
}) {
  const { t } = useSettings();
  const [menu, setMenu] = useState<string | null>(null);
  const { naming, setNaming, save, remove } = useFolderEditing({
    folder,
    onFolder,
    onChanged,
    onToast,
  });

  const nameInput = naming && (
    <FolderNameInput
      naming={naming}
      onName={(name) => setNaming((current) => current && { ...current, name })}
      onSave={() => void save()}
      onCancel={() => setNaming(null)}
      className="notes-chip is-editing"
    />
  );

  return (
    <div className="notes-chips" role="tablist" aria-label={t("notes.folders")}>
      <button
        type="button"
        role="tab"
        aria-selected={folder === "all"}
        onClick={() => onFolder("all")}
        className="notes-chip"
      >
        {t("notes.all")}
        <span className="notes-chip__count">{total}</span>
      </button>
      {folders.map((item) =>
        naming?.id === item.id ? (
          <span key={item.id}>{nameInput}</span>
        ) : (
          <span key={item.id} className="relative">
            <FolderChip
              folder={item}
              name={folderName(item)}
              selected={folder === item.id}
              onSelect={() => onFolder(item.id)}
              onMenu={() => {
                if (item.role !== "daily") setMenu(item.id);
              }}
            />
            {menu === item.id && (
              <Menu onClose={() => setMenu(null)}>
                <MenuItem
                  label={t("notes.rename")}
                  onClick={() => {
                    setMenu(null);
                    setNaming({ id: item.id, name: item.name });
                  }}
                />
                <MenuItem
                  label={t("notes.delete-folder")}
                  danger
                  onClick={() => {
                    setMenu(null);
                    void remove(item.id);
                  }}
                />
              </Menu>
            )}
          </span>
        ),
      )}
      {naming && naming.id === null ? (
        nameInput
      ) : (
        <button
          type="button"
          onClick={() => setNaming({ id: null, name: "" })}
          aria-label={t("notes.new-folder")}
          title={t("notes.new-folder")}
          className="notes-chip is-add"
        >
          <Icon name="plus" className="size-3" />
        </button>
      )}
    </div>
  );
}

/** A folder chip, which a dragged note can also be dropped on. */
function FolderChip({
  folder,
  name,
  selected,
  onSelect,
  onMenu,
}: {
  folder: NoteFolder;
  name: string;
  selected: boolean;
  onSelect: () => void;
  onMenu: () => void;
}) {
  const drop = useNoteDrop({ kind: "folder", folderId: folder.id, name });
  return (
    <button
      ref={drop.ref}
      type="button"
      role="tab"
      aria-selected={selected}
      onClick={onSelect}
      onContextMenu={(event) => {
        event.preventDefault();
        onMenu();
      }}
      className={`notes-chip${drop.over ? " is-drop" : ""}`}
    >
      <Icon name={folder.role === "daily" ? "calendar" : "folder"} className="size-3" />
      {name}
      {folder.count > 0 && <span className="notes-chip__count">{folder.count}</span>}
    </button>
  );
}

/** The way into Trash, which a dragged note can also be dropped on. */
function TrashButton({ count, onOpen }: { count: number; onOpen: () => void }) {
  const { t } = useSettings();
  const drop = useNoteDrop({ kind: "trash" });
  return (
    <button
      ref={drop.ref}
      type="button"
      onClick={onOpen}
      className={`notes-trash-open${drop.over ? " is-drop" : ""}`}
      aria-label={t("notes.trash-title")}
      title={t("notes.trash-title")}
    >
      <Icon name="trash" className="size-3.5" />
      {count > 0 && <span className="notes-chip__count">{count}</span>}
    </button>
  );
}

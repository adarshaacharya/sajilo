import {
  DndContext,
  type DragEndEvent,
  DragOverlay,
  type DragStartEvent,
  PointerSensor,
  pointerWithin,
  useDroppable,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import {
  arrayMove,
  SortableContext,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import {
  type CSSProperties,
  type PointerEventHandler,
  type ReactNode,
  useCallback,
  useId,
  useState,
} from "react";
import { useSWRConfig } from "swr";
import { Icon } from "../../../shared/components/icon";
import type { Toast } from "../../../shared/components/toast";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { track } from "../../../shared/lib/usage";
import type { NoteSummary } from "../../../types/api/NoteSummary";
import type { NotesList } from "../../../types/api/NotesList";

/**
 * Drag a note from the list onto a folder to move it there, or onto Trash to
 * throw it away: the folder chips and trash button in the popover, the
 * sidebar in the Notes window. Either comes with Undo. Pinned notes can also
 * be dragged up and down their group to arrange it; the rest keep to the
 * order they were edited in, under their date headings.
 *
 * dnd-kit's pointer sensor rather than HTML drag and drop: Tauri's own file
 * drop takes HTML drags over on Windows, and the popover needs that file drop
 * for Documents' photos. No keyboard sensor either: Enter and Space on a row
 * open the note, and the note's ⋯ › Move to does the same from the keyboard.
 */
const FOLDER = "note-folder:";
const TRASH = "note-trash";
/** The SWR key every view of the notes list shares. */
const LIST = "notes-list";

type Dragged = { note: NoteSummary };
export type DropTarget = { kind: "folder"; folderId: string; name: string } | { kind: "trash" };

export function NoteDragProvider({
  onMoved,
  onToast,
  children,
}: {
  onMoved: () => void;
  onToast: (toast: Toast) => void;
  children: ReactNode;
}) {
  const { t } = useSettings();
  const { cache, mutate } = useSWRConfig();
  const [held, setHeld] = useState<NoteSummary | null>(null);
  // Some travel first, so a click on a row still opens it.
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 6 } }));

  const onDragStart = useCallback(({ active }: DragStartEvent) => {
    setHeld((active.data.current as Dragged | undefined)?.note ?? null);
  }, []);

  const onDragEnd = useCallback(
    ({ active, over }: DragEndEvent) => {
      setHeld(null);
      const note = (active.data.current as Dragged | undefined)?.note;
      if (!note || !over) return;
      const sorted = (over.data.current as Sorted | undefined)?.sortable;
      if (sorted) {
        if (!note.pinned || over.id === active.id) return;
        const from = sorted.items.indexOf(note.id);
        const to = sorted.items.indexOf(String(over.id));
        if (from < 0 || to < 0) return;
        track("action.note-reorder");
        const order = arrayMove(sorted.items.map(String), from, to);
        // Shown in its new order at once, everywhere the list is, while the
        // shell stores it; back as it was if that fails.
        const shown = cache.get(LIST)?.data as NotesList | undefined;
        mutate<NotesList>(
          LIST,
          async () => {
            await api.notesReorderPinned(order);
            return api.notesList();
          },
          shown
            ? {
                optimisticData: withPinnedOrder(shown, order),
                rollbackOnError: true,
                revalidate: false,
              }
            : { revalidate: false },
        ).catch((error) => onToast({ text: String(error) }));
        return;
      }
      const target = over.data.current as DropTarget | undefined;
      if (!target || !("kind" in target)) return;
      if (target.kind === "trash") {
        track("action.note-drag-trash");
        api
          .notesTrash(note.id)
          .then(() => {
            onMoved();
            onToast({
              text: t("notes.trashed"),
              action: {
                label: t("notes.undo"),
                run: () => void api.notesRestore(note.id).then(onMoved),
              },
            });
          })
          .catch((error) => onToast({ text: String(error) }));
        return;
      }
      if (target.folderId === note.folderId) return;
      const from = note.folderId;
      track("action.note-drag-move");
      api
        .notesMove(note.id, target.folderId)
        .then(() => {
          onMoved();
          onToast({
            text: t("notes.moved").replace("{folder}", target.name),
            action: {
              label: t("notes.undo"),
              run: () => void api.notesMove(note.id, from).then(onMoved),
            },
          });
        })
        .catch((error) => onToast({ text: String(error) }));
    },
    [cache, mutate, onMoved, onToast, t],
  );

  return (
    <DndContext
      sensors={sensors}
      collisionDetection={pointerWithin}
      onDragStart={onDragStart}
      onDragEnd={onDragEnd}
      onDragCancel={() => setHeld(null)}
    >
      {children}
      <DragOverlay dropAnimation={null}>
        {held && (
          <div className="note-drag-chip">
            <Icon name="notes" className="size-3.5 shrink-0" />
            <span className="truncate">{held.title || t("notes.untitled")}</span>
          </div>
        )}
      </DragOverlay>
    </DndContext>
  );
}

type Sorted = { sortable?: { items: (string | number)[] } };

/** `list` with the notes in `order` taking the places those same notes held,
 * as the shell arranges them. */
function withPinnedOrder(list: NotesList, order: string[]): NotesList {
  const moving = new Set(order);
  const next = order
    .map((id) => list.notes.find((note) => note.id === id))
    .filter((note): note is NoteSummary => !!note);
  let at = 0;
  const notes = list.notes.map((note) => (moving.has(note.id) ? (next[at++] ?? note) : note));
  return { ...list, notes };
}

/**
 * One group of the list. The Pinned group's rows can be dragged into a new
 * order; every other group is a plain list.
 */
export function NoteGroupRows({
  group,
  children,
}: {
  group: { key: string; notes: NoteSummary[] };
  children: ReactNode;
}) {
  const list = <ul>{children}</ul>;
  if (group.key !== "pinned") return list;
  return (
    <SortableContext
      items={group.notes.map((note) => note.id)}
      strategy={verticalListSortingStrategy}
    >
      {list}
    </SortableContext>
  );
}

/**
 * A note row that can be picked up: onto a folder or Trash, and a pinned
 * one also up and down the Pinned group. Outside a provider it does nothing.
 */
export function useNoteDrag(note: NoteSummary) {
  const { setNodeRef, listeners, isDragging, transform, transition } = useSortable({
    id: note.id,
    data: { note } satisfies Dragged,
    // Only the Pinned group has an order of its own to drop into.
    disabled: { draggable: false, droppable: !note.pinned },
  });
  // dnd-kit types its listeners loosely; the pointer sensor's is this.
  const onPointerDown = listeners?.onPointerDown as PointerEventHandler | undefined;
  const style: CSSProperties | undefined = note.pinned
    ? { transform: CSS.Translate.toString(transform), transition }
    : undefined;
  return { ref: setNodeRef, onPointerDown, isDragging, style };
}

/**
 * Somewhere a held note can be dropped: a folder or Trash; null for a row
 * that takes nothing. `over` is a note held over it that it would take (a
 * folder doesn't take its own notes), to light it up.
 */
export function useNoteDrop(target: DropTarget | null) {
  const own = useId();
  const { setNodeRef, isOver, active } = useDroppable({
    id: !target ? own : target.kind === "trash" ? TRASH : `${FOLDER}${target.folderId}`,
    data: target ?? undefined,
    disabled: !target,
  });
  const note = (active?.data.current as Dragged | undefined)?.note;
  const takes =
    !!note && !!target && (target.kind === "trash" || note.folderId !== target.folderId);
  return { ref: setNodeRef, over: isOver && takes, dragging: !!note };
}

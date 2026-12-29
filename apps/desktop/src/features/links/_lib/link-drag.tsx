import {
  type CollisionDetection,
  DndContext,
  type DragEndEvent,
  DragOverlay,
  type Modifier,
  PointerSensor,
  useDndContext,
  useDraggable,
  useDroppable,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import { type PointerEventHandler, type ReactNode, useCallback, useState } from "react";
import type { Toast } from "../../../shared/components/toast";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import type { LinkSummary } from "../../../types/api/LinkSummary";
import type { NoteFolder } from "../../../types/api/NoteFolder";
import { SiteMark } from "../_components/site-mark";
import { linkTitle } from "./link-title";

/**
 * Drag a link from the list onto a folder's chip to file it there, with Undo.
 *
 * A pointer sensor rather than HTML drag and drop, for the reasons given in
 * Notes (`note-drag.tsx`). From the keyboard, a link's ⋯ › Move to folder
 * does the same.
 */
type Held = { link: LinkSummary };
type Target = { folder: NoteFolder };

/** The folder chip under the pointer, by where it is on screen right now.
 * The chips stay in view while the list scrolls under them, so a position
 * measured when the drag began could be out of date. */
const chipUnderPointer: CollisionDetection = ({ droppableContainers, pointerCoordinates }) => {
  if (!pointerCoordinates) return [];
  const { x, y } = pointerCoordinates;
  return droppableContainers
    .filter(({ node }) => {
      const box = node.current?.getBoundingClientRect();
      return box && x >= box.left && x <= box.right && y >= box.top && y <= box.bottom;
    })
    .map(({ id }) => ({ id }));
};

/** Hangs the held link just below the pointer, inside the window, so it never
 * covers the folder being aimed at. */
const belowPointer: Modifier = ({
  activatorEvent,
  activeNodeRect,
  overlayNodeRect,
  windowRect,
  transform,
}) => {
  if (!(activatorEvent instanceof PointerEvent) || !activeNodeRect) return transform;
  const x = activatorEvent.clientX - activeNodeRect.left + transform.x + 8;
  const y = activatorEvent.clientY - activeNodeRect.top + transform.y + 16;
  if (!overlayNodeRect || !windowRect) return { ...transform, x, y };
  const right = windowRect.width - 8 - overlayNodeRect.width - activeNodeRect.left;
  return { ...transform, x: Math.min(x, right), y };
};
const OVERLAY_MODIFIERS = [belowPointer];

/** Sideways only, to reach a folder past the edge of the row. The list has
 * no need to scroll: the folders are always in view. */
const AUTO_SCROLL = { threshold: { x: 0.2, y: 0 } };

export function LinkDragProvider({
  onMoved,
  onToast,
  children,
}: {
  onMoved: () => void;
  onToast: (toast: Toast) => void;
  children: ReactNode;
}) {
  const { t } = useSettings();
  const [held, setHeld] = useState<LinkSummary | null>(null);
  // Some travel first, so a click on a row still opens its site.
  const sensors = useSensors(useSensor(PointerSensor, { activationConstraint: { distance: 6 } }));

  const move = useCallback(
    async (link: LinkSummary, folder: NoteFolder) => {
      const from = link.folderId;
      const moveTo = async (folderId: string) => {
        try {
          await api.notesMove(link.id, folderId);
          onMoved();
          return true;
        } catch (error) {
          onToast({ text: String(error) });
          return false;
        }
      };
      if (!(await moveTo(folder.id))) return;
      onToast({
        text: t("notes.moved").replace("{folder}", folder.name),
        action: { label: t("notes.undo"), run: () => void moveTo(from) },
      });
    },
    [onMoved, onToast, t],
  );

  const onDragEnd = ({ active, over }: DragEndEvent) => {
    setHeld(null);
    const link = (active.data.current as Held | undefined)?.link;
    const folder = (over?.data.current as Target | undefined)?.folder;
    if (link && folder && folder.id !== link.folderId) void move(link, folder);
  };

  const title = held && linkTitle(held);
  return (
    <DndContext
      sensors={sensors}
      collisionDetection={chipUnderPointer}
      autoScroll={AUTO_SCROLL}
      onDragStart={({ active }) => setHeld((active.data.current as Held | undefined)?.link ?? null)}
      onDragEnd={onDragEnd}
      onDragCancel={() => setHeld(null)}
    >
      {children}
      <DragOverlay dropAnimation={null} modifiers={OVERLAY_MODIFIERS}>
        {title && (
          <div className="note-drag-chip">
            <SiteMark mark={title.mark} className="size-3.5 shrink-0" />
            <span className="truncate">{title.text || t("notes.untitled")}</span>
          </div>
        )}
      </DragOverlay>
    </DndContext>
  );
}

/** A link's row, to pick up. */
export function useLinkDrag(link: LinkSummary) {
  const { setNodeRef, listeners, isDragging } = useDraggable({
    id: link.id,
    data: { link } satisfies Held,
  });
  // dnd-kit types its listeners loosely; the pointer sensor's is this.
  const onPointerDown = listeners?.onPointerDown as PointerEventHandler | undefined;
  return { ref: setNodeRef, onPointerDown, isDragging };
}

/** A folder's chip, to drop a link on. `over` is a link held over it that it
 * would take: a folder doesn't take its own. */
export function useLinkDrop(folder: NoteFolder) {
  const { setNodeRef, isOver, active } = useDroppable({
    id: `link-folder:${folder.id}`,
    data: { folder } satisfies Target,
  });
  const link = (active?.data.current as Held | undefined)?.link;
  return { ref: setNodeRef, over: isOver && !!link && link.folderId !== folder.id };
}

/** Whether a link is in hand. */
export function useLinkHeld(): boolean {
  return useDndContext().active !== null;
}

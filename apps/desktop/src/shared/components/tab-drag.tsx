import {
  type CollisionDetection,
  closestCorners,
  DndContext,
  type DragEndEvent,
  DragOverlay,
  type DragStartEvent,
  KeyboardSensor,
  MeasuringStrategy,
  PointerSensor,
  pointerWithin,
  rectIntersection,
  useDraggable,
  useDroppable,
  useSensor,
  useSensors,
} from "@dnd-kit/core";
import { sortableKeyboardCoordinates } from "@dnd-kit/sortable";
import { type PointerEventHandler, type ReactNode, useCallback, useState } from "react";
import { type ModulePrefs, useSettings } from "../context/settings-context";
import { moveTab, tabGroups, withTabGroups } from "../lib/tab-arrange";
import { Icon } from "./icon";
import { TABS } from "./tab-bar";

/**
 * Drag a tab between the tab bar and More, where they are: a tab on the bar
 * dropped on the More button or the More list goes under More; a tab from
 * More dropped on the bar takes that place, pushing the bar's last tab under
 * More when it is full. Today and the More button stay where they are.
 *
 * A drop target's id says where a drop lands: `bar:/news` and `more:/radio`
 * are "before this tab"; anything else after the prefix (`more:button`,
 * `more:list`) is the end of that list.
 */
export const DROP_BAR = "bar:";
export const DROP_MORE = "more:";
/**
 * Settings › Customize arranges the same tabs as chips, in this same drag
 * context so a chip can be dropped straight on the tab bar. Its ids carry
 * this prefix (`chip:/news`), and its lists `group:bar`; it handles its own
 * drags (see `TabArranger`), this provider only the bar's.
 */
export const CHIP = "chip:";
export const GROUP = "group:";

export const isChip = (id: string) => id.startsWith(CHIP);
const onBar = (id: string) => id.startsWith(DROP_BAR) || id.startsWith(DROP_MORE);

/**
 * Whatever the pointer is over wins; between targets, the nearest. A tab
 * from the bar only lands on the bar or More; a chip also on its lists, where
 * the nearest goes by corners, as a grid of chips wants.
 */
const collision: CollisionDetection = (args) => {
  const chip = isChip(String(args.active.id));
  const droppableContainers = chip
    ? args.droppableContainers
    : args.droppableContainers.filter((target) => onBar(String(target.id)));
  const narrowed = { ...args, droppableContainers };
  const within = pointerWithin(narrowed);
  if (within.length > 0) return within;
  return chip ? closestCorners(narrowed) : rectIntersection(narrowed);
};

/**
 * The settings after tab `to` is dropped on `target`, a bar or More drop id;
 * null if the drop goes nowhere.
 */
export function dropOnBar(modules: ModulePrefs, to: string, target: string): ModulePrefs | null {
  const group = target.startsWith(DROP_BAR) ? "bar" : target.startsWith(DROP_MORE) ? "more" : null;
  if (!group) return null;
  const place = target.slice(group === "bar" ? DROP_BAR.length : DROP_MORE.length);
  if (place === to) return null;
  const groups = tabGroups(TABS, modules);
  // Today is first whatever happens: dropped on it, a tab goes first after it.
  const before = !place.startsWith("/") ? undefined : place === "/" ? groups.bar[0] : place;
  return withTabGroups(modules, TABS, moveTab(groups, to, group, before));
}

export function TabDragProvider({ children }: { children: ReactNode }) {
  const { t, setModules } = useSettings();
  const [dragging, setDragging] = useState<string | null>(null);
  const sensors = useSensors(
    // A tab is a link and a chip opens a menu: a click without travel still
    // does that.
    useSensor(PointerSensor, { activationConstraint: { distance: 5 } }),
    // Chips only: a tab on the bar is a link, and Enter opens it.
    useSensor(KeyboardSensor, { coordinateGetter: sortableKeyboardCoordinates }),
  );

  const onDragStart = useCallback(({ active }: DragStartEvent) => {
    setDragging(String(active.id));
  }, []);

  const onDragEnd = useCallback(
    ({ active, over }: DragEndEvent) => {
      setDragging(null);
      const to = String(active.id);
      if (isChip(to) || !over) return;
      setModules((current) => dropOnBar(current, to, String(over.id)) ?? current);
    },
    [setModules],
  );

  const chip = dragging !== null && isChip(dragging);
  const held = dragging?.replace(CHIP, "");
  const tab = held ? TABS.find((item) => item.to === held) : undefined;

  return (
    <DndContext
      sensors={sensors}
      collisionDetection={collision}
      // Settings' empty lists open to a drop box only once a drag has begun;
      // measured just the once, they would stay a line nothing lands on.
      measuring={{ droppable: { strategy: MeasuringStrategy.Always } }}
      onDragStart={onDragStart}
      onDragEnd={onDragEnd}
      onDragCancel={() => setDragging(null)}
    >
      {children}
      <DragOverlay dropAnimation={null}>
        {/* One overlay for both: a context draws only one. A chip keeps its
            Settings look, a tab from the bar its own. */}
        {tab && chip ? (
          <div className="tab-editor__row is-lifted">
            <Icon name={tab.icon} className="size-3" />
            <span>{t(tab.labelKey)}</span>
          </div>
        ) : tab ? (
          <div className="tab-drag-chip">
            <Icon name={tab.icon} className="size-3.5" />
            <span>{t(tab.labelKey)}</span>
          </div>
        ) : null}
      </DragOverlay>
    </DndContext>
  );
}

/**
 * A tab that can be picked up and dropped on: the ref goes on its element,
 * the listeners too. `drag` false for Today and More, which only take drops.
 */
export function useTabDrag(to: string, dropId: string, drag = true) {
  const draggable = useDraggable({ id: to, disabled: !drag });
  const droppable = useDroppable({ id: dropId });
  const ref = useCallback(
    (node: HTMLElement | null) => {
      draggable.setNodeRef(node);
      droppable.setNodeRef(node);
    },
    [draggable.setNodeRef, droppable.setNodeRef],
  );
  const lifted = draggable.active !== null;
  return {
    ref,
    // The pointer only: the attributes would make a link read as a button,
    // and the keyboard's Enter is the link's.
    handlers: (drag && draggable.listeners
      ? { onPointerDown: draggable.listeners.onPointerDown }
      : {}) as { onPointerDown?: PointerEventHandler<HTMLElement> },
    isDragging: draggable.isDragging,
    // Lit only for another tab coming in, not the one held over its own place.
    // A chip from Settings is the same tab: `chip:/news` over News isn't lit.
    isOver: droppable.isOver && lifted && String(draggable.active?.id).replace(CHIP, "") !== to,
    lifted,
  };
}

export function useTabDropZone(id: string) {
  const { setNodeRef, isOver, active } = useDroppable({ id });
  return { ref: setNodeRef, isOver: isOver && active !== null };
}

import { useMemo, useRef } from "react";
import { api } from "../../../shared/lib/ipc";

/** Further than a click wobbles. */
const FAR = 4;
/** What a press is for already. */
const TAKEN = "button, a, select, textarea, input, [role=button], [role=listbox], [role=dialog]";

/**
 * Moves the window by any empty part of it. In the bar's text box too: there,
 * dragging over words selects them, so only while it is empty.
 */
export function useDrag() {
  const from = useRef<{ x: number; y: number } | null>(null);
  return useMemo(
    () => ({
      onPointerDown: (event: React.PointerEvent) => {
        const taken = (event.target as Element).closest(TAKEN);
        const empty = taken instanceof HTMLTextAreaElement && taken.value === "";
        if (event.button !== 0 || (taken && !empty)) return;
        from.current = { x: event.clientX, y: event.clientY };
        // A quick pull is outside the window by its first move.
        event.currentTarget.setPointerCapture(event.pointerId);
      },
      // An empty part would take the keyboard from the text box.
      onMouseDown: (event: React.MouseEvent) => {
        if (!(event.target as Element).closest(TAKEN)) event.preventDefault();
      },
      onPointerMove: (event: React.PointerEvent) => {
        const start = from.current;
        if (!start || Math.hypot(event.clientX - start.x, event.clientY - start.y) < FAR) return;
        from.current = null;
        event.currentTarget.releasePointerCapture(event.pointerId);
        void api.assistantDrag().catch(() => {});
      },
      onPointerUp: () => {
        from.current = null;
      },
      onPointerCancel: () => {
        from.current = null;
      },
    }),
    [],
  );
}

import { useAssistantParts } from "../../../shared/lib/assistant";
import { api } from "../../../shared/lib/ipc";
import type { AssistantPart } from "../../../types/api/AssistantPart";
import type { AssistantParts } from "../../../types/api/AssistantParts";

export interface PartsControl {
  parts: AssistantParts;
  /** Downloads a part, or null for whatever is missing. `agrees` is for the
   * button that says what pressing it agrees to; before it was pressed once,
   * nothing else downloads anything. */
  get: (part: AssistantPart | null, agrees?: boolean) => void;
}

export function useParts(): PartsControl | null {
  const parts = useAssistantParts();
  if (!parts) return null;
  return {
    parts,
    get: (part, agrees = false) => void api.assistantPartsGet(part, agrees).catch(() => {}),
  };
}

/** Something is on its way, whether it moves or not. */
export const isBusy = (parts: AssistantParts) => parts.queue.length > 0;

/** What was asked for first is still on its way. A second voice, later on,
 * shows how far it is on its own row instead. */
export const isComing = (parts: AssistantParts) =>
  isBusy(parts) && !(parts.complete && parts.download === "running");

/** It isn't here and isn't on its way, so downloading it is what there is to
 * do. */
export const isToGet = (parts: AssistantParts) =>
  !isComing(parts) && !parts.have.includes("understands");

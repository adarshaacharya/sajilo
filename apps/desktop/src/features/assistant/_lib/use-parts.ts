import { useState } from "react";
import { useAssistantParts } from "../../../shared/lib/assistant";
import { api } from "../../../shared/lib/ipc";
import type { AssistantPart } from "../../../types/api/AssistantPart";
import type { AssistantParts } from "../../../types/api/AssistantParts";

export interface PartsControl {
  parts: AssistantParts;
  /** The tick, until it was agreed to once. */
  agreed: boolean;
  setAgreed: (agreed: boolean) => void;
  /** How often a download was pressed without the tick, which then asks for
   * attention. */
  nudge: number;
  /** Downloads a part, or null for whatever is missing. */
  get: (part: AssistantPart | null) => void;
}

/** The parts and the one rule for getting them: no download before the tick. */
export function useParts(): PartsControl | null {
  const parts = useAssistantParts();
  const [ticked, setTicked] = useState(false);
  const [nudge, setNudge] = useState(0);
  if (!parts) return null;
  const agreed = parts.agreed || ticked;
  return {
    parts,
    agreed,
    setAgreed: (next) => {
      setTicked(next);
      setNudge(0);
    },
    nudge,
    get: (part) => {
      if (agreed) void api.assistantPartsGet(part, true).catch(() => {});
      else setNudge((times) => times + 1);
    },
  };
}

/** Something is on its way, whether it moves or not. */
export const isBusy = (parts: AssistantParts) => parts.queue.length > 0;

/** What was asked for first is still on its way. A second voice, later on,
 * shows how far it is on its own row instead. */
export const isComing = (parts: AssistantParts) =>
  isBusy(parts) && !(parts.complete && parts.download === "running");

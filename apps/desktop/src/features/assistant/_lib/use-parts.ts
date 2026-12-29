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
  /** A download was pressed without the tick, so the tick asks for attention. */
  nudge: boolean;
  /** Downloads a part, or null for whatever is missing. */
  get: (part: AssistantPart | null) => void;
}

/** The parts and the one rule for getting them: no download before the tick. */
export function useParts(): PartsControl | null {
  const parts = useAssistantParts();
  const [ticked, setTicked] = useState(false);
  const [nudge, setNudge] = useState(false);
  if (!parts) return null;
  const agreed = parts.agreed || ticked;
  return {
    parts,
    agreed,
    setAgreed: (next) => {
      setTicked(next);
      setNudge(false);
    },
    nudge,
    get: (part) => {
      if (agreed) void api.assistantPartsGet(part, true).catch(() => {});
      else setNudge(true);
    },
  };
}

/** Something is on its way, whether it moves or not. */
export const isBusy = (parts: AssistantParts) => parts.queue.length > 0;

import { useCallback, useEffect } from "react";
import useSWR from "swr";
import type { AssistantInfo } from "../../types/api/AssistantInfo";
import type { AssistantParts } from "../../types/api/AssistantParts";
import { api } from "./ipc";

const PARTS_CHANGED = "sajilo://assistant-parts";

/** Follows what of the assistant is on this computer, from any window. */
function useOnPartsChanged(onChanged: (parts: AssistantParts) => void) {
  useEffect(() => {
    let stop: (() => void) | undefined;
    let live = true;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<AssistantParts>(PARTS_CHANGED, (event) => onChanged(event.payload)),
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
  }, [onChanged]);
}

/** What this build's assistant can do, or null when it has none: then nothing
 * on screen mentions one. */
export function useAssistant(): AssistantInfo | null {
  const { data, mutate } = useSWR("assistant-info", () => api.assistantInfo(), {
    revalidateOnFocus: false,
  });
  // Hearing comes and goes with its part.
  useOnPartsChanged(useCallback(() => void mutate(), [mutate]));
  return data ?? null;
}

/** What of the assistant is here and what is on its way, as it happens. */
export function useAssistantParts(): AssistantParts | null {
  const { data, mutate } = useSWR("assistant-parts", () => api.assistantParts(), {
    revalidateOnFocus: false,
  });
  useOnPartsChanged(useCallback((parts) => void mutate(parts, { revalidate: false }), [mutate]));
  return data ?? null;
}

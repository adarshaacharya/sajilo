import useSWR from "swr";
import type { AssistantInfo } from "../../types/api/AssistantInfo";
import { api } from "./ipc";

/** What this build's assistant can do, or null when it has none: then nothing
 * on screen mentions one. */
export function useAssistant(): AssistantInfo | null {
  const { data } = useSWR("assistant-info", () => api.assistantInfo(), {
    revalidateOnFocus: false,
  });
  return data ?? null;
}

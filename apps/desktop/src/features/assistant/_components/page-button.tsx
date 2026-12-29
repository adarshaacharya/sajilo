import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import { pageOf, screenName } from "../_lib/screens";
import { Action } from "./foot";

/** Opens a screen of the app and leaves: the assistant's window goes away. */
export function openPage(route: string) {
  void api.openScreen(route).catch(() => {});
  void api.assistantHide().catch(() => {});
}

/**
 * With every answer, the page it came from. The most common slip is the right
 * part of the app shown the wrong way (one bill, when the whole list was
 * wanted), and this puts that one press away.
 */
export function OpenPage({ look }: { look: AssistantLook }) {
  const { t } = useSettings();
  const route = pageOf(look);
  const label =
    look.kind === "day"
      ? t("assistant.open-day")
      : look.kind === "worldTime"
        ? t("assistant.open-clock")
        : t("assistant.open-page").replace("{screen}", screenName(route, t));
  return <Action label={label} shortcut="enter" tone="main" onPress={() => openPage(route)} />;
}

import { useSettings } from "../../../shared/context/settings-context";
import { currentDirectory } from "../../../shared/lib/directory";
import { openExternalLink } from "../../../shared/lib/external-link";
import { api } from "../../../shared/lib/ipc";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import { findContact } from "../_lib/find-contact";
import { pageOf, screenName } from "../_lib/screens";
import { Action } from "./foot";

/** Opens a screen of the app and leaves: the assistant's window goes away. */
export function openPage(route: string) {
  void api.openScreen(route).catch(() => {});
  void api.assistantHide().catch(() => {});
}

/** Opens a page of the web, and leaves too. */
export function openSite(url: string) {
  void openExternalLink(url);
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
  // Where the answer is itself something to open, Enter is that one's.
  const second =
    look.kind === "news" ||
    (look.kind === "contact" && findContact(currentDirectory(), look).websites.length > 0);
  return (
    <Action
      label={label}
      shortcut={second ? undefined : "enter"}
      tone={second ? "quiet" : "main"}
      onPress={() => {
        void api
          .assistantUsed()
          .catch(() => {})
          .then(() => openPage(route));
      }}
    />
  );
}

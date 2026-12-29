import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { screenName } from "../_lib/screens";

/** Opens a screen of the app and leaves: the assistant's window goes away. */
export function openPage(route: string) {
  void api.openScreen(route).catch(() => {});
  void api.assistantHide().catch(() => {});
}

/**
 * Under every answer, the page it came from. The most common slip is the
 * right part of the app shown the wrong way (one bill, when the whole list
 * was wanted), and this puts that one press away.
 */
export function PageButton({ route, label }: { route: string; label?: string }) {
  const { t } = useSettings();
  return (
    <button type="button" className="assistant__page-btn" onClick={() => openPage(route)}>
      <span className="min-w-0 flex-1 truncate">
        {label ?? t("assistant.open-page").replace("{screen}", screenName(route, t))}
      </span>
      <Icon name="chevronRight" className="size-4 shrink-0 text-accent-mark" />
    </button>
  );
}

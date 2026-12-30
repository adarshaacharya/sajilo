import { useSettings } from "../context/settings-context";
import { useAssistant } from "../lib/assistant";
import { api } from "../lib/ipc";
import { Icon } from "./icon";

/** Opens the assistant's window ready to type; its shortcut opens it
 * listening. First of the header's icons, and the only one in the accent. */
export function AskButton({ iconClassName }: { iconClassName?: string }) {
  const { t } = useSettings();
  if (!useAssistant()) return null;
  return (
    <button
      type="button"
      onClick={() => api.assistantOpen().catch(() => {})}
      aria-label={t("assistant.name")}
      title={t("assistant.name")}
      data-opens-assistant
      className="icon-btn shrink-0 text-accent-mark!"
    >
      <Icon name="ask" className={iconClassName} />
    </button>
  );
}

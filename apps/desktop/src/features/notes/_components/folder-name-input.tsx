import { useSettings } from "../../../shared/context/settings-context";
import { LIMITS } from "../../../shared/lib/limits";
import type { FolderNaming } from "../_lib/use-folder-editing";

/** Where a folder's name is typed: Enter or a click away keeps it, Escape
 * drops it. */
export function FolderNameInput({
  naming,
  onName,
  onSave,
  onCancel,
  className,
}: {
  naming: FolderNaming;
  onName: (name: string) => void;
  onSave: () => void;
  onCancel: () => void;
  className: string;
}) {
  const { t } = useSettings();
  return (
    <input
      // biome-ignore lint/a11y/noAutofocus: opened by the user's own click, to type into
      autoFocus
      value={naming.name}
      maxLength={LIMITS.FOLDER}
      onChange={(event) => onName(event.target.value)}
      onKeyDown={(event) => {
        if (event.key === "Enter") onSave();
        if (event.key === "Escape") {
          event.preventDefault();
          onCancel();
        }
      }}
      onBlur={onSave}
      placeholder={t("notes.folder-name")}
      aria-label={t("notes.folder-name")}
      className={className}
    />
  );
}

import { useState } from "react";
import type { Toast } from "../../../shared/components/toast";
import { api } from "../../../shared/lib/ipc";

/** A folder being named: a new one (`id` null) or one being renamed. */
export type FolderNaming = { id: string | null; name: string };

/**
 * Making, renaming and deleting folders, for the popover's folder chips and
 * the Notes window's sidebar alike. The rules (a name taken, the Daily
 * folder kept) are the shell's; this only asks and reports.
 */
export function useFolderEditing({
  folder,
  parent = null,
  onFolder,
  onChanged,
  onToast,
}: {
  /** The folder being looked at, to step back to All if it's deleted. */
  folder: string;
  /** The Links folder's id, for the folders inside Links; none for Notes'. */
  parent?: string | null;
  onFolder: (id: string) => void;
  onChanged: () => void;
  onToast: (toast: Toast) => void;
}) {
  const [naming, setNaming] = useState<FolderNaming | null>(null);

  const save = async () => {
    if (!naming) return;
    const name = naming.name.trim();
    setNaming(null);
    if (!name) return;
    try {
      if (naming.id) await api.notesRenameFolder(naming.id, name);
      else onFolder(await api.notesCreateFolder(name, parent));
      onChanged();
    } catch (error) {
      onToast({ text: String(error) });
    }
  };

  const remove = async (id: string) => {
    try {
      await api.notesDeleteFolder(id);
      if (folder === id) onFolder("all");
      onChanged();
    } catch (error) {
      onToast({ text: String(error) });
    }
  };

  return { naming, setNaming, save, remove };
}

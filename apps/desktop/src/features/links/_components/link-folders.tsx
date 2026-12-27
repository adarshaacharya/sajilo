import { useState } from "react";
import { Icon } from "../../../shared/components/icon";
import { Menu, MenuItem } from "../../../shared/components/menu";
import type { Toast } from "../../../shared/components/toast";
import { useSettings } from "../../../shared/context/settings-context";
import type { NoteFolder } from "../../../types/api/NoteFolder";
import { FolderNameInput } from "../../notes/_components/folder-name-input";
import { useFolderEditing } from "../../notes/_lib/use-folder-editing";

/** All, then the folders inside Links, then a way to make one. Right click
 * (or a long look at ⋯ on touch) renames or deletes; an empty folder only. */
export function LinkFolders({
  folders,
  rootId,
  total,
  folder,
  onFolder,
  onChanged,
  onToast,
}: {
  folders: NoteFolder[];
  rootId: string;
  total: number;
  folder: string;
  onFolder: (id: string) => void;
  onChanged: () => void;
  onToast: (toast: Toast) => void;
}) {
  const { t } = useSettings();
  const [menu, setMenu] = useState<string | null>(null);
  const { naming, setNaming, save, remove } = useFolderEditing({
    folder,
    parent: rootId,
    onFolder,
    onChanged,
    onToast,
  });

  const nameInput = naming && (
    <FolderNameInput
      naming={naming}
      onName={(name) => setNaming((current) => current && { ...current, name })}
      onSave={() => void save()}
      onCancel={() => setNaming(null)}
      className="notes-chip is-editing"
    />
  );

  return (
    <div className="notes-chips" role="tablist" aria-label={t("notes.folders")}>
      <button
        type="button"
        role="tab"
        aria-selected={folder === "all"}
        onClick={() => onFolder("all")}
        className="notes-chip"
      >
        {t("notes.all")}
        <span className="notes-chip__count">{total}</span>
      </button>
      {folders.map((item) =>
        naming?.id === item.id ? (
          <span key={item.id}>{nameInput}</span>
        ) : (
          <span key={item.id} className="relative">
            <button
              type="button"
              role="tab"
              aria-selected={folder === item.id}
              onClick={() => onFolder(item.id)}
              onContextMenu={(event) => {
                event.preventDefault();
                setMenu(item.id);
              }}
              className="notes-chip"
            >
              <Icon name="folder" className="size-3" />
              {item.name}
              {item.count > 0 && <span className="notes-chip__count">{item.count}</span>}
            </button>
            {menu === item.id && (
              <Menu onClose={() => setMenu(null)}>
                <MenuItem
                  label={t("notes.rename")}
                  onClick={() => {
                    setMenu(null);
                    setNaming({ id: item.id, name: item.name });
                  }}
                />
                <MenuItem
                  label={t("notes.delete-folder")}
                  danger
                  onClick={() => {
                    setMenu(null);
                    void remove(item.id);
                  }}
                />
              </Menu>
            )}
          </span>
        ),
      )}
      {naming && naming.id === null ? (
        nameInput
      ) : (
        <button
          type="button"
          onClick={() => setNaming({ id: null, name: "" })}
          aria-label={t("notes.new-folder")}
          title={t("notes.new-folder")}
          className="notes-chip is-add"
        >
          <Icon name="plus" className="size-3" />
        </button>
      )}
    </div>
  );
}

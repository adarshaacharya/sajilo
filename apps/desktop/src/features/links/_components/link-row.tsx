import { useState } from "react";
import { Icon } from "../../../shared/components/icon";
import { Menu, MenuItem } from "../../../shared/components/menu";
import type { Toast } from "../../../shared/components/toast";
import { useSettings } from "../../../shared/context/settings-context";
import { openExternalLink } from "../../../shared/lib/external-link";
import { api } from "../../../shared/lib/ipc";
import { track } from "../../../shared/lib/usage";
import type { LinkSummary } from "../../../types/api/LinkSummary";
import type { NoteFolder } from "../../../types/api/NoteFolder";
import { bareAddress, linkLabel } from "../../notes/_lib/link-label";
import { useLinkDrag } from "../_lib/link-drag";
import { linkTitle } from "../_lib/link-title";
import { SiteMark } from "./site-mark";

/**
 * One saved link. A click opens the site, a drag files it in a folder; ⋯ (or a right click) holds the
 * rest: edit its words in place, copy, star, move, Trash, and the note
 * behind it for anything longer. The mark and how the address reads are
 * worked out from the address alone: nothing is fetched to show a link.
 */
export function LinkRow({
  link,
  folder,
  folders,
  rootId,
  onEdit,
  onOpenNote,
  onChanged,
  onToast,
}: {
  link: LinkSummary;
  /** Its folder's name, where the list mixes folders; null inside one. */
  folder: string | null;
  /** The folders inside Links, to move it to. */
  folders: NoteFolder[];
  /** The Links folder itself: a link in no folder. */
  rootId: string;
  /** Change its words, in the list. */
  onEdit: () => void;
  /** Open the note it is kept as: more lines about it, a reminder. */
  onOpenNote: () => void;
  onChanged: () => void;
  onToast: (toast: Toast) => void;
}) {
  const { t } = useSettings();
  const [menu, setMenu] = useState<"main" | "move" | null>(null);
  const label = link.address ? linkLabel(link.address) : null;
  const title = linkTitle(link).text || t("notes.untitled");
  const drag = useLinkDrag(link);
  // Under it, where it leads: a site we know and the page's short name for a
  // link with words, else the address itself (without its `https://`), unless
  // the first line already says exactly that.
  const under =
    link.words && label?.site && label.text !== label.site
      ? `${label.site} · ${label.text}`
      : link.address && bareAddress(link.address);
  const site = under && under !== title ? under : null;

  const open = () => {
    if (!link.address) {
      onOpenNote();
      return;
    }
    track("action.link-open");
    void openExternalLink(link.address);
  };

  const trash = async () => {
    setMenu(null);
    await api.notesTrash(link.id);
    onChanged();
    onToast({
      text: t("links.trashed"),
      action: {
        label: t("notes.undo"),
        run: () => void api.notesRestore(link.id).then(onChanged),
      },
    });
  };

  const copy = async () => {
    setMenu(null);
    if (!link.address) return;
    try {
      await navigator.clipboard.writeText(link.address);
      onToast({ text: t("links.copied") });
    } catch {
      /* The webview refused: nothing was copied, and nothing claims it was. */
    }
  };

  const moveTo = async (folderId: string) => {
    setMenu(null);
    if (folderId === link.folderId) return;
    try {
      await api.notesMove(link.id, folderId);
      onChanged();
    } catch (error) {
      onToast({ text: String(error) });
    }
  };

  return (
    <div className={`link-row${drag.isDragging ? " is-lifted" : ""}`}>
      <button
        ref={drag.ref}
        type="button"
        onClick={open}
        onPointerDown={drag.onPointerDown}
        onContextMenu={(event) => {
          event.preventDefault();
          setMenu("main");
        }}
        className="link-row__open"
        title={link.address ?? undefined}
      >
        <span className="link-row__mark">
          <SiteMark mark={label?.mark ?? null} className="size-3.5" />
        </span>
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-1.5">
            {link.pinned && <Icon name="starFill" className="size-2.5 shrink-0 text-accent-mark" />}
            <span className="min-w-0 truncate text-[13px] font-semibold">{title}</span>
            {link.nextReminder && (
              <span title={t("notes.has-reminder")} className="shrink-0">
                <Icon name="bell" className="size-2.5 text-accent-mark" />
              </span>
            )}
          </span>
          {(site || folder) && (
            <span className="mt-0.5 flex items-center gap-1.5 text-[12px] text-text-secondary">
              {site && <span className="min-w-0 truncate">{site}</span>}
              {folder && (
                <span className="link-row__folder">
                  <Icon name="folder" className="size-2.5 shrink-0" />
                  <span className="min-w-0 truncate">{folder}</span>
                </span>
              )}
            </span>
          )}
        </span>
      </button>
      <button
        type="button"
        className="link-row__more"
        aria-label={t("notes.more")}
        title={t("notes.more")}
        aria-expanded={menu !== null}
        onClick={() => setMenu((current) => (current ? null : "main"))}
      >
        <Icon name="ellipsis" className="size-3.5" />
      </button>
      {menu === "main" && (
        <Menu onClose={() => setMenu(null)}>
          {link.address && (
            <MenuItem
              label={t("links.open")}
              onClick={() => {
                setMenu(null);
                open();
              }}
            />
          )}
          {link.address && (
            <MenuItem
              label={t("links.edit")}
              onClick={() => {
                setMenu(null);
                onEdit();
              }}
            />
          )}
          {link.address && <MenuItem label={t("links.copy")} onClick={() => void copy()} />}
          <MenuItem
            label={link.pinned ? t("notes.unpin") : t("notes.pin")}
            onClick={() => {
              setMenu(null);
              void api.notesPin(link.id, !link.pinned).then(onChanged);
            }}
          />
          {folders.length > 0 && (
            <MenuItem label={t("links.move")} onClick={() => setMenu("move")} />
          )}
          <MenuItem
            label={t("links.open-note")}
            onClick={() => {
              setMenu(null);
              onOpenNote();
            }}
          />
          <div className="notes-menu__divider" />
          <MenuItem label={t("notes.trash")} danger onClick={() => void trash()} />
        </Menu>
      )}
      {menu === "move" && (
        <Menu onClose={() => setMenu(null)}>
          <p className="notes-menu__label">{t("notes.move-to")}</p>
          <MenuItem
            label={t("links.no-folder")}
            checked={link.folderId === rootId}
            onClick={() => void moveTo(rootId)}
          />
          {folders.map((item) => (
            <MenuItem
              key={item.id}
              label={item.name}
              checked={link.folderId === item.id}
              onClick={() => void moveTo(item.id)}
            />
          ))}
        </Menu>
      )}
    </div>
  );
}

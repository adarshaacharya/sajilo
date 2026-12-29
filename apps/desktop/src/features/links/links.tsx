import { useCallback, useState } from "react";
import { useNavigate, useSearchParams } from "react-router";
import useSWR from "swr";
import { useHeaderInner } from "../../shared/components/header-slot";
import { Icon } from "../../shared/components/icon";
import { type Toast, ToastBar } from "../../shared/components/toast";
import { Toggle } from "../../shared/components/toggle";
import { useSettings } from "../../shared/context/settings-context";
import { api } from "../../shared/lib/ipc";
import { LIMITS } from "../../shared/lib/limits";
import { track } from "../../shared/lib/usage";
import { useLinkOffer } from "../../shared/lib/use-link-offer";
import type { LinkSaved } from "../../types/api/LinkSaved";
import type { LinkSummary } from "../../types/api/LinkSummary";
import type { NoteFolder } from "../../types/api/NoteFolder";
import { NoteEditor } from "../notes/_components/note-editor";
import { useNotesChanged } from "../notes/_lib/use-note-editing";
import { LinkFolders } from "./_components/link-folders";
import { LinkRow } from "./_components/link-row";
import { SaveBar } from "./_components/save-bar";
import { LinkDragProvider } from "./_lib/link-drag";

/** The folder picked, kept while the app runs so leaving the page and coming
 * back returns to it. */
let folderInSession = "all";

/**
 * Links: web addresses kept to come back to, each with a few words, in
 * folders of their own. A link is saved in one step (copy it anywhere, then
 * "Save copied link" here or in the tray menu, or paste it in the box at the
 * top); the words come after, and are optional.
 *
 * A link is stored as a note (`crate::notes::save_link`), so it is searched,
 * backed up, reminded of and trashed like one. This page never reads the
 * clipboard, decides what is a link, or contacts a site.
 */
export function Links() {
  const { t } = useSettings();
  const navigate = useNavigate();
  const [params] = useSearchParams();
  const { data: list, mutate } = useSWR("links-list", () => api.linksList());
  const [folder, setFolderState] = useState(folderInSession);
  const [editing, setEditing] = useState<string | null>(params.get("open"));
  /** The link just saved, its words still open to type under its row. */
  const [fresh, setFresh] = useState<LinkSaved | null>(null);
  /** The link picked with Edit: its words and address, open under its row. */
  const [changing, setChanging] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [toast, setToast] = useState<Toast | null>(null);
  const [offer, setOffer] = useLinkOffer();

  const refresh = useCallback(() => void mutate(), [mutate]);
  useNotesChanged(refresh);

  const folders = list?.folders ?? [];
  const rootId = list?.folderId ?? "";
  // A folder deleted elsewhere while it was picked: back to All.
  const picked = folder === "all" || folders.some((item) => item.id === folder) ? folder : "all";
  const setFolder = (id: string) => {
    folderInSession = id;
    setFolderState(id);
  };

  const closeEditor = useCallback(() => {
    setEditing(null);
    refresh();
  }, [refresh]);
  useHeaderInner(editing ? { title: t("links.title"), onBack: closeEditor } : null);

  /** Shows a link just saved in the list, ready for its words. */
  const settle = async (saved: LinkSaved) => {
    // Saved from inside a folder, a new link belongs in it; one saved before
    // stays where it was filed.
    const here =
      saved.created && picked !== "all"
        ? await api.linksSave(saved.address, "", picked).catch(() => saved)
        : saved;
    await mutate();
    setChanging(null);
    setFresh({ ...here, created: saved.created });
    if (!saved.created) setToast({ text: t("links.already") });
  };

  const savePasted = async (address: string) => {
    setBusy(true);
    try {
      const saved = await api.linksSave(address, "", null);
      track("action.link-save");
      await settle(saved);
    } finally {
      setBusy(false);
    }
  };

  const saveCopied = async () => {
    if (busy) return;
    setBusy(true);
    try {
      const result = await api.linksSaveCopied();
      if (result.saved) {
        await settle(result.saved);
      } else {
        setToast({ text: result.tooLong ? t("links.too-long") : t("links.nothing-copied") });
      }
    } catch (error) {
      setToast({ text: String(error) });
    } finally {
      setBusy(false);
    }
  };

  /** The words typed for the link just saved. */
  const saveWords = async (words: string) => {
    const link = fresh;
    setFresh(null);
    if (!link || words.trim() === link.words) return;
    try {
      // Nothing typed leaves a new link bare; it never empties older words.
      if (words.trim()) await api.linksSave(link.address, words, null);
      refresh();
    } catch (error) {
      setToast({ text: String(error) });
    }
  };

  const undoFresh = async () => {
    const link = fresh;
    setFresh(null);
    if (!link) return;
    await api.notesTrash(link.id).catch(() => {});
    refresh();
  };

  if (editing) {
    const current = list?.links.find((link) => link.id === editing);
    const all: NoteFolder[] = [
      { id: rootId, name: t("links.title"), role: "user", count: 0 },
      ...folders,
    ];
    return (
      <>
        <NoteEditor
          key={editing}
          id={editing}
          pinned={current?.pinned ?? false}
          // No "Open in window": the Notes window lists notes, not links.
          inWindow
          folders={rootId ? all : []}
          folderName={(item) => item?.name ?? t("links.title")}
          // A `[[title]]` written in a link's note leads into Notes.
          onOpenTitle={(title) => void openNote(title, navigate)}
          onChanged={refresh}
          onClosed={closeEditor}
          onToast={setToast}
        />
        <ToastBar toast={toast} onDone={() => setToast(null)} />
      </>
    );
  }

  const shown = (list?.links ?? []).filter((link) => picked === "all" || link.folderId === picked);
  const groups = groupLinks(shown, t("notes.pinned"));

  return (
    <LinkDragProvider onMoved={refresh} onToast={setToast}>
      <div className="links-page">
        <SaveBar busy={busy} onSave={savePasted} onSaveCopied={() => void saveCopied()} />
        <LinkFolders
          folders={folders}
          rootId={rootId}
          total={list?.links.length ?? 0}
          folder={picked}
          onFolder={setFolder}
          onChanged={refresh}
          onToast={setToast}
        />
        {list && shown.length === 0 && (
          <div className="links-empty">
            <Icon name="link" className="size-5 text-text-muted" />
            <p className="text-[13px] font-semibold">
              {picked === "all" ? t("links.empty") : t("links.empty-folder")}
            </p>
            <p className="text-[12px] leading-relaxed text-text-muted">{t("links.empty-how")}</p>
          </div>
        )}
        {groups.map((group) => (
          <section key={group.key}>
            <h3 className="notes-group-label">{group.label}</h3>
            <ul>
              {group.links.map((link) => (
                <li key={link.id}>
                  {changing === link.id && link.address ? (
                    <EditBox
                      id={link.id}
                      address={link.address}
                      words={link.words}
                      onDone={() => {
                        setChanging(null);
                        refresh();
                      }}
                    />
                  ) : (
                    <LinkRow
                      link={link}
                      folder={
                        picked === "all"
                          ? (folders.find((item) => item.id === link.folderId)?.name ?? null)
                          : null
                      }
                      folders={folders}
                      rootId={rootId}
                      onEdit={() => {
                        setFresh(null);
                        setChanging(link.id);
                      }}
                      onOpenNote={() => setEditing(link.id)}
                      onChanged={refresh}
                      onToast={setToast}
                    />
                  )}
                  {fresh?.id === link.id && changing !== link.id && (
                    <WordsBox
                      link={fresh}
                      onSave={(words) => void saveWords(words)}
                      onUndo={() => void undoFresh()}
                    />
                  )}
                </li>
              ))}
            </ul>
          </section>
        ))}
        {offer !== null && (
          <div className="links-offer">
            <Toggle label={t("settings.link-offer")} checked={offer} onChange={setOffer} />
          </div>
        )}
      </div>
      <ToastBar toast={toast} onDone={() => setToast(null)} />
    </LinkDragProvider>
  );
}

/**
 * Edit, in place of a link's row: its name and its address, each labelled,
 * with Save and Cancel. Enter saves, Escape cancels. What counts as an
 * address, and whether it is already saved, is the shell's to say: a
 * refusal shows here and the form stays open.
 */
function EditBox({
  id,
  address,
  words,
  onDone,
}: {
  id: string;
  address: string;
  words: string;
  onDone: () => void;
}) {
  const { t } = useSettings();
  const [nextWords, setWords] = useState(words);
  const [nextAddress, setAddress] = useState(address);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  const save = async () => {
    if (busy) return;
    if (nextWords.trim() === words && nextAddress.trim() === address) {
      onDone();
      return;
    }
    setBusy(true);
    try {
      await api.linksEdit(id, nextAddress, nextWords);
      onDone();
    } catch (failure) {
      setError(String(failure));
    } finally {
      setBusy(false);
    }
  };

  const onKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "Escape") {
      event.preventDefault();
      onDone();
    }
  };

  return (
    <form
      className="links-edit"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <label className="links-edit__field">
        <span className="links-edit__label">{t("links.field-name")}</span>
        <input
          // biome-ignore lint/a11y/noAutofocus: shown by the user's own pick of Edit
          autoFocus
          type="text"
          value={nextWords}
          maxLength={LIMITS.TITLE}
          onChange={(event) => setWords(event.target.value)}
          onKeyDown={onKeyDown}
          placeholder={t("links.words-placeholder")}
          className="links-words__input"
        />
      </label>
      <label className="links-edit__field">
        <span className="links-edit__label">{t("links.field-link")}</span>
        <input
          // Not `type="url"`: what is an address is the shell's call, and the
          // webview's own check would refuse the form before it is asked.
          type="text"
          inputMode="url"
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          value={nextAddress}
          // Room for more than fits, so a link too long to save is refused
          // whole rather than cut to one that isn't.
          maxLength={LIMITS.LINK * 4}
          onChange={(event) => {
            setAddress(event.target.value);
            setError(null);
          }}
          onKeyDown={onKeyDown}
          placeholder="https://"
          aria-invalid={error !== null}
          className="links-words__input"
        />
      </label>
      {error && <p className="links-edit__error">{error}</p>}
      <div className="flex justify-end gap-2">
        <button type="button" onClick={onDone} className="btn-ghost text-[11px]">
          {t("notes.cancel")}
        </button>
        <button
          type="submit"
          disabled={busy || !nextAddress.trim()}
          className="settings-btn settings-btn--accent text-[11px]"
        >
          {t("links.save")}
        </button>
      </div>
    </form>
  );
}

/** Under the link just saved: a line for a few words about it. Enter or a
 * click away keeps them, Escape leaves it bare; Undo takes a link saved by
 * mistake back out. */
function WordsBox({
  link,
  onSave,
  onUndo,
}: {
  link: LinkSaved;
  onSave: (words: string) => void;
  onUndo: () => void;
}) {
  const { t } = useSettings();
  const [words, setWords] = useState(link.words);
  return (
    <div className="links-words">
      <input
        // biome-ignore lint/a11y/noAutofocus: shown by the user's own click on "Save copied link"
        autoFocus
        type="text"
        value={words}
        maxLength={LIMITS.TITLE}
        onChange={(event) => setWords(event.target.value)}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === "Enter" || event.key === "Escape") {
            event.preventDefault();
            onSave(event.key === "Enter" ? words : link.words);
          }
        }}
        onBlur={() => onSave(words)}
        placeholder={t("links.words-placeholder")}
        aria-label={t("links.words-placeholder")}
        className="links-words__input"
      />
      {link.created && (
        <button
          type="button"
          className="links-words__undo"
          // Before the input's blur, which would keep the link.
          onMouseDown={(event) => {
            event.preventDefault();
            onUndo();
          }}
        >
          {t("notes.undo")}
        </button>
      )}
    </div>
  );
}

/** Starred first, then under the heading of when each was saved or last
 * changed, in the shell's order. */
function groupLinks(links: LinkSummary[], starred: string) {
  const groups: { key: string; label: string; links: LinkSummary[] }[] = [];
  const pinned = links.filter((link) => link.pinned);
  if (pinned.length > 0) groups.push({ key: "pinned", label: starred, links: pinned });
  for (const link of links) {
    if (link.pinned) continue;
    const last = groups.at(-1);
    if (last && last.key === link.group) last.links.push(link);
    else groups.push({ key: link.group, label: link.groupLabel, links: [link] });
  }
  return groups;
}

/** The note called `title`, opened in Notes; nothing when there is none. */
async function openNote(title: string, navigate: (to: string) => void) {
  const wanted = title.trim().toLocaleLowerCase();
  const notes = await api.notesList().catch(() => null);
  const found = notes?.notes.find((note) => note.title.trim().toLocaleLowerCase() === wanted);
  if (found) navigate(`/notes?open=${encodeURIComponent(found.id)}`);
}

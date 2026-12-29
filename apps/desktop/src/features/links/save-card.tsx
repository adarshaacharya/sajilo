import { useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "../../shared/components/icon";
import { useSettings } from "../../shared/context/settings-context";
import { clockText } from "../../shared/lib/clock-format";
import { api } from "../../shared/lib/ipc";
import { LIMITS } from "../../shared/lib/limits";
import { useFitWindow } from "../../shared/lib/use-fit-window";
import type { LinkCardState } from "../../types/api/LinkCardState";
import type { LinkCardTime } from "../../types/api/LinkCardTime";
import type { LinkCardView } from "../../types/api/LinkCardView";
import { useSentenceNumerals } from "../focus/_lib/format";
import { useReminderText } from "../notes/_components/note-reminders";
import { bareAddress, linkLabel } from "../notes/_lib/link-label";
import { SiteMark } from "./_components/site-mark";

/** Another link was saved while this card was up; see `commands::link_card`. */
const CHANGED = "sajilo://link-card-changed";
/** How long the card stays when nobody touches it. */
const STAYS_MS = 8000;
/** The same for one that only offers to save: nobody asked for it. */
const OFFER_STAYS_MS = 6000;

/** The card's title and the line under it when there is no link to show. */
const WITHOUT_LINK = {
  nothing: ["links.card.nothing", "links.card.nothing-how"],
  notWeb: ["links.card.not-web", "links.card.nothing-how"],
  tooLong: ["links.card.too-long", "links.card.too-long-how"],
  failed: ["links.card.failed", "links.card.failed-how"],
} as const satisfies Partial<Record<LinkCardState, readonly [string, string]>>;

const TIME_LABELS: Record<
  string,
  "links.card.hour" | "links.card.evening" | "links.card.tomorrow"
> = {
  hour: "links.card.hour",
  evening: "links.card.evening",
  tomorrow: "links.card.tomorrow",
};

type List = "folder" | "remind" | null;

/**
 * A link copied in any app is offered here first: its address and Save. Left
 * alone, that goes away and nothing is saved.
 *
 * What "Save copied link" shows, and Save turns into: the link is saved, and this says
 * where, with a box for a few words, its folder, a reminder, and Undo. It
 * closes by itself unless it is being used, and closing it any way keeps
 * what was typed: the shell holds the words as they are written.
 *
 * With no link on the clipboard it is a box to paste one into. This page
 * never reads the clipboard, and what counts as a link is the shell's to say.
 */
export function SaveCard() {
  const { t } = useSettings();
  const [view, setView] = useState<LinkCardView | null>(null);
  const [words, setWords] = useState("");
  const [address, setAddress] = useState("");
  const [list, setList] = useState<List>(null);
  /** Something was typed or changed: the card now waits to be closed. */
  const [touched, setTouched] = useState(false);
  const [over, setOver] = useState(false);
  /** Moved to another folder here, so it no longer is "already" there. */
  const [moved, setMoved] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  /** Counts links shown and keys pressed: each starts the wait again. */
  const [round, setRound] = useState(0);
  const [activity, setActivity] = useState(0);
  const [element, setElement] = useState<HTMLDivElement | null>(null);
  const box = useRef<HTMLInputElement>(null);
  const folderButton = useRef<HTMLButtonElement>(null);
  const remindButton = useRef<HTMLButtonElement>(null);
  useFitWindow(element);
  const offered = view?.state === "offered";

  const show = useCallback((next: LinkCardView | null) => {
    setView(next);
    setWords(next?.link?.words ?? "");
    setAddress("");
    setList(null);
    setTouched(false);
    setMoved(false);
    setError(null);
    setRound((count) => count + 1);
  }, []);

  useEffect(() => {
    const load = () => void api.linkCard().then(show, () => {});
    load();
    let stop: (() => void) | undefined;
    let live = true;
    void import("@tauri-apps/api/event")
      .then(({ listen }) => listen(CHANGED, load))
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      })
      .catch(() => {});
    return () => {
      live = false;
      stop?.();
    };
  }, [show]);

  // The cursor starts in the box, and the words a link had come selected.
  // The card is out of sight until its window fits it, and nothing hidden can
  // be focused, so this waits for it to show.
  // biome-ignore lint/correctness/useExhaustiveDependencies: each link shown
  useEffect(() => {
    let frame = 0;
    const start = () => {
      const input = box.current;
      if (input && getComputedStyle(input).visibility !== "hidden") {
        input.focus();
        input.select();
        return;
      }
      frame = requestAnimationFrame(start);
    };
    if (view && view.state !== "removed" && !offered) start();
    return () => cancelAnimationFrame(frame);
  }, [round, element, offered]);

  const close = useCallback(() => void api.linkCardClose().catch(() => {}), []);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new link or a key pressed starts the wait again
  useEffect(() => {
    if (!view || touched || list || over || busy) return;
    const timer = window.setTimeout(close, offered ? OFFER_STAYS_MS : STAYS_MS);
    return () => window.clearTimeout(timer);
  }, [view, touched, list, over, busy, offered, round, activity, close]);

  const closeList = useCallback(() => {
    (list === "folder" ? folderButton : remindButton).current?.focus();
    setList(null);
  }, [list]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      setActivity((count) => count + 1);
      if (event.key !== "Escape" || event.defaultPrevented || event.isComposing) return;
      if (list) closeList();
      else close();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [list, close, closeList]);

  if (!view) return null;
  const { link, state } = view;

  /** Runs one of the card's changes and shows what came of it. */
  const run = async (change: Promise<LinkCardView>): Promise<boolean> => {
    setBusy(true);
    setError(null);
    try {
      setView(await change);
      return true;
    } catch (failure) {
      setError(String(failure));
      return false;
    } finally {
      setBusy(false);
    }
  };

  const type = (value: string) => {
    if (!link) return;
    setWords(value);
    setTouched(true);
    void api.linkCardWords(link.id, value).catch(() => {});
  };

  const saveAddress = () => {
    if (busy) return;
    if (!address.trim()) return close();
    setBusy(true);
    api
      .linkCardSave(address)
      .then((next) => {
        // Refused, what was pasted stays in the box to be put right.
        if (next.link) show(next);
        else setView(next);
      })
      .catch((failure) => setError(String(failure)))
      .finally(() => setBusy(false));
  };

  /** Saves the link on offer. The card stays where it is and grows into the
   * one for a saved link, rather than coming up anew. */
  const accept = async () => {
    if (!view.offered) return;
    await run(
      api.linkCardSave(view.offered).then((next) => {
        setWords(next.link?.words ?? "");
        return next;
      }),
    );
  };

  const filed = async (change: Promise<LinkCardView>) => {
    setTouched(true);
    if (!(await run(change))) return;
    setMoved(true);
    closeList();
  };

  const remind = async (when: string) => {
    setTouched(true);
    if (await run(api.linkCardRemind(when))) closeList();
  };

  const undo = async () => {
    setList(null);
    // Removed, the card is as untouched as when it came up, and goes the same way.
    if (!(await run(api.linkCardUndo()))) return;
    setTouched(false);
    window.setTimeout(() => element?.querySelector<HTMLElement>("[data-put-back]")?.focus(), 0);
  };

  const putBack = async () => {
    if (!(await run(api.linkCardPutBack()))) return;
    setRound((count) => count + 1);
  };

  const root = t("links.title");
  const folder =
    view.folders.find((item) => item.id === link?.folderId)?.name ?? (link ? root : "");
  const named = (key: "links.card.saved" | "links.card.already") =>
    t(key).replace("{folder}", () => folder);

  const closeButton = (
    <button
      type="button"
      className="save-card__close"
      onClick={close}
      aria-label={t("links.card.close")}
      title={t("links.card.close")}
    >
      <Icon name="close" className="size-2.5" />
    </button>
  );
  const shell = {
    key: round,
    ref: setElement,
    className: "save-card",
    role: "dialog",
    "aria-labelledby": "save-card-title",
    "data-tauri-drag-region": true,
    onMouseEnter: () => setOver(true),
    onMouseLeave: () => setOver(false),
  };
  const { key, ...card } = shell;

  if (view.offered) {
    const label = linkLabel(view.offered);
    return (
      <div key={key} {...card}>
        <div className="save-card__head" data-tauri-drag-region>
          <span className="save-card__mark" data-tauri-drag-region>
            <SiteMark mark={label?.mark ?? null} className="size-[22px]" />
          </span>
          <div className="save-card__names" data-tauri-drag-region>
            <p
              id="save-card-title"
              role="status"
              className="save-card__title"
              data-tauri-drag-region
            >
              {t("links.card.offer")}
            </p>
            <p className="save-card__under" title={view.offered} data-tauri-drag-region>
              {bareAddress(view.offered)}
            </p>
          </div>
          <button
            type="button"
            className="save-card__button"
            onClick={() => void accept()}
            disabled={busy}
          >
            {t("links.card.save")}
          </button>
          {closeButton}
        </div>
        {error && (
          <p className="save-card__error" role="alert">
            {error}
          </p>
        )}
      </div>
    );
  }

  if (!link) {
    return (
      <div key={key} {...card}>
        <WithoutLink state={state} close={closeButton} />
        <form
          onSubmit={(event) => {
            event.preventDefault();
            saveAddress();
          }}
        >
          <input
            ref={box}
            type="text"
            inputMode="url"
            autoComplete="off"
            autoCapitalize="off"
            spellCheck={false}
            value={address}
            // Room for more than fits, so a link too long to save is refused
            // whole rather than cut to one that isn't.
            maxLength={LIMITS.LINK * 4}
            onChange={(event) => {
              setAddress(event.target.value);
              setTouched(true);
              setError(null);
            }}
            placeholder="https://"
            aria-label={t("links.card.paste")}
            aria-describedby="save-card-under"
            className="save-card__box"
          />
          <div className="save-card__row" data-tauri-drag-region>
            <button type="submit" disabled={busy || !address.trim()} className="save-card__button">
              {t("links.card.save")}
            </button>
          </div>
        </form>
        {error && <p className="save-card__error">{error}</p>}
      </div>
    );
  }

  const removed = state === "removed";
  const label = linkLabel(link.address);
  const title = removed
    ? t("links.card.removed")
    : named(state === "already" && !moved ? "links.card.already" : "links.card.saved");
  // Nothing to take back on a link saved before, nor once words are typed.
  const canUndo = state === "saved" && words.trim() === link.words;

  return (
    <div key={key} {...card}>
      <div className="save-card__head" data-tauri-drag-region>
        <span className={`save-card__mark${removed ? " is-removed" : ""}`} data-tauri-drag-region>
          <SiteMark mark={label?.mark ?? null} className="size-[22px]" />
          {!removed && (
            <span className="save-card__tick">
              <Icon name="checkmark" className="size-2" />
            </span>
          )}
        </span>
        <div className="save-card__names" data-tauri-drag-region>
          <p
            id="save-card-title"
            role="status"
            className="save-card__title"
            title={title}
            data-tauri-drag-region
          >
            {title}
          </p>
          <p className="save-card__under" title={link.address} data-tauri-drag-region>
            {bareAddress(link.address)}
          </p>
        </div>
        {removed ? (
          <button
            type="button"
            data-put-back
            className="save-card__button"
            onClick={() => void putBack()}
            disabled={busy}
          >
            {t("links.card.put-back")}
          </button>
        ) : (
          closeButton
        )}
      </div>

      {!removed && (
        <input
          ref={box}
          type="text"
          value={words}
          maxLength={LIMITS.TITLE}
          onChange={(event) => type(event.target.value)}
          onKeyDown={(event) => {
            if (event.key !== "Enter" || event.nativeEvent.isComposing) return;
            event.preventDefault();
            close();
          }}
          placeholder={t("links.card.words")}
          aria-label={t("links.card.words")}
          className="save-card__box"
        />
      )}

      {!removed && (
        <div className="save-card__row" data-tauri-drag-region>
          <button
            ref={folderButton}
            type="button"
            className={`save-card__pick save-card__pick--folder${
              link.folderId === view.rootId ? "" : " is-set"
            }`}
            aria-haspopup="menu"
            aria-expanded={list === "folder"}
            aria-label={t("links.card.folder").replace("{folder}", () => folder)}
            title={folder}
            onClick={() => setList(list === "folder" ? null : "folder")}
          >
            <Icon name="folder" className="size-3.5 shrink-0" />
            <span className="min-w-0 truncate">{folder}</span>
            <Icon name="chevronDown" className="size-2.5 shrink-0" />
          </button>
          <RemindButton
            ref={remindButton}
            view={view}
            open={list === "remind"}
            onClick={() => setList(list === "remind" ? null : "remind")}
          />
          <span className="save-card__end">
            {canUndo && (
              <button
                type="button"
                className="save-card__undo"
                onClick={() => void undo()}
                disabled={busy}
              >
                {t("links.card.undo")}
              </button>
            )}
            <button type="button" className="save-card__button" onClick={close}>
              {t("links.card.done")}
            </button>
          </span>
        </div>
      )}

      {list === "folder" && (
        <FolderList
          view={view}
          root={root}
          current={link.folderId}
          onPick={(id) => (id === link.folderId ? closeList() : void filed(api.linkCardMove(id)))}
          onNew={(name) => void filed(api.linkCardNewFolder(name))}
        />
      )}
      {list === "remind" && <TimeList times={view.times} onPick={(when) => void remind(when)} />}
      {error && (
        <p className="save-card__error" role="alert">
          {error}
        </p>
      )}
    </div>
  );
}

/** Why there is no link, over the box to paste one into. */
function WithoutLink({ state, close }: { state: LinkCardState; close: React.ReactNode }) {
  const { t } = useSettings();
  const numerals = useSentenceNumerals();
  const [title, under] = WITHOUT_LINK[state as keyof typeof WITHOUT_LINK] ?? WITHOUT_LINK.nothing;
  return (
    <div className="save-card__head" data-tauri-drag-region>
      <span className="save-card__mark is-removed" data-tauri-drag-region>
        <SiteMark mark={null} className="size-[22px]" />
      </span>
      <div className="save-card__names" data-tauri-drag-region>
        <p id="save-card-title" role="status" className="save-card__title" data-tauri-drag-region>
          {t(title)}
        </p>
        <p id="save-card-under" className="save-card__under is-words" data-tauri-drag-region>
          {t(under).replace(
            "{n}",
            LIMITS.LINK.toLocaleString(numerals === "devanagari" ? "ne-NP-u-nu-deva" : "en-US"),
          )}
        </p>
      </div>
      {close}
    </div>
  );
}

function RemindButton({
  view,
  open,
  onClick,
  ref,
}: {
  view: LinkCardView;
  open: boolean;
  onClick: () => void;
  ref: React.Ref<HTMLButtonElement>;
}) {
  const { t } = useSettings();
  const reminderText = useReminderText();
  const picked = view.times.find((time) => time.picked);
  // One of the card's own times by its short name; any other by its day.
  const set = picked
    ? t(
        picked.when === "tomorrow"
          ? "links.card.tomorrow-short"
          : (TIME_LABELS[picked.when] ?? "links.card.hour"),
      )
    : view.reminder
      ? reminderText(view.reminder)
      : null;
  return (
    <button
      ref={ref}
      type="button"
      className={`save-card__pick${set ? " is-set" : ""}`}
      aria-haspopup="menu"
      aria-expanded={open}
      aria-label={set ? `${t("links.card.remind")}: ${set}` : undefined}
      onClick={onClick}
    >
      <Icon name="bell" className="size-3.5 shrink-0" />
      <span className="min-w-0 truncate">{set ?? t("links.card.remind")}</span>
    </button>
  );
}

/** A list opened inside the card, under its row. The arrow keys move through
 * it, starting at the one in force. */
function CardList({ label, children }: { label: string; children: React.ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const items = ref.current;
    const start =
      items?.querySelector<HTMLElement>('[aria-checked="true"]') ??
      items?.querySelector<HTMLElement>("button");
    start?.focus();
  }, []);
  return (
    <div
      ref={ref}
      role="menu"
      tabIndex={-1}
      aria-label={label}
      className="save-card__list"
      onKeyDown={(event) => {
        if (event.target instanceof HTMLInputElement) return;
        const items = [...(ref.current?.querySelectorAll<HTMLElement>("button") ?? [])];
        const at = items.indexOf(document.activeElement as HTMLElement);
        const to = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: items.length - 1 }[
          event.key
        ];
        if (to === undefined) return;
        event.preventDefault();
        items[(to + items.length) % items.length]?.focus();
      }}
    >
      {children}
    </div>
  );
}

function FolderList({
  view,
  root,
  current,
  onPick,
  onNew,
}: {
  view: LinkCardView;
  root: string;
  current: string;
  onPick: (id: string) => void;
  onNew: (name: string) => void;
}) {
  const { t } = useSettings();
  /** The new folder's name while it is typed; null before. */
  const [name, setName] = useState<string | null>(null);
  const add = useRef<HTMLButtonElement>(null);
  return (
    <CardList label={t("links.card.folders")}>
      {[{ id: view.rootId, name: root }, ...view.folders].map((item) => (
        <button
          key={item.id}
          type="button"
          role="menuitemradio"
          aria-checked={item.id === current}
          className="save-card__item"
          title={item.name}
          onClick={() => onPick(item.id)}
        >
          <Icon name={item.id === current ? "checkmark" : "folder"} className="size-3.5 shrink-0" />
          <span className="min-w-0 flex-1 truncate">{item.name}</span>
        </button>
      ))}
      {name === null ? (
        <button
          ref={add}
          type="button"
          role="menuitem"
          className="save-card__item is-new"
          onClick={() => setName("")}
        >
          <Icon name="plus" className="size-3.5 shrink-0" />
          <span className="min-w-0 flex-1 truncate">{t("links.card.new-folder")}</span>
        </button>
      ) : (
        <input
          // biome-ignore lint/a11y/noAutofocus: opened by the user's own click, to type into
          autoFocus
          type="text"
          value={name}
          maxLength={LIMITS.FOLDER}
          onChange={(event) => setName(event.target.value)}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing) return;
            if (event.key === "Enter") {
              event.preventDefault();
              if (name.trim()) onNew(name);
            } else if (event.key === "Escape") {
              // Out of the name, not out of the card.
              event.preventDefault();
              setName(null);
              window.setTimeout(() => add.current?.focus(), 0);
            }
          }}
          placeholder={t("links.card.folder-name")}
          aria-label={t("links.card.folder-name")}
          className="save-card__box save-card__name"
        />
      )}
    </CardList>
  );
}

function TimeList({ times, onPick }: { times: LinkCardTime[]; onPick: (when: string) => void }) {
  const { t, numerals, clock24 } = useSettings();
  return (
    <CardList label={t("links.card.remind")}>
      {times.map((time) => (
        <button
          key={time.when}
          type="button"
          role="menuitemradio"
          aria-checked={time.picked}
          className="save-card__item"
          onClick={() => onPick(time.when)}
        >
          <Icon name={time.picked ? "checkmark" : "bell"} className="size-3.5 shrink-0" />
          <span className="min-w-0 flex-1 truncate">
            {t(TIME_LABELS[time.when] ?? "links.card.hour")}
          </span>
          <span className="save-card__time">{clockText(time, numerals, clock24)}</span>
        </button>
      ))}
    </CardList>
  );
}

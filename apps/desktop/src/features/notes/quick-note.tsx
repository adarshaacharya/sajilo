import { useCallback, useEffect, useRef, useState } from "react";
import useSWR from "swr";
import { Icon } from "../../shared/components/icon";
import { useSettings } from "../../shared/context/settings-context";
import { api } from "../../shared/lib/ipc";
import { LIMITS } from "../../shared/lib/limits";
import { track } from "../../shared/lib/usage";
import { NepaliToggle } from "./_components/nepali-toggle";

/** Sent each time the shortcut brings this up; see
 * `commands::note_windows::show_quick_note`. */
const SHOWN = "sajilo://quick-note-shown";
/** A word typed in English letters has ended: time to turn it into Nepali. */
const WORD_END = /[\s.,!?;:)]$/;
/** Notes offered besides today's: the pinned ones first, then the latest. */
const TARGETS = 5;

const TODAY = "today";

/**
 * The quick note: one line, over whatever app is in front, from a shortcut
 * pressed anywhere. Enter adds it to today's note under the time (or, picked
 * with Tab, to the end of another note) and puts the window away; Escape or
 * a click elsewhere puts it away unsaved. `[]` at the start makes it a task.
 */
export function QuickNote() {
  const { t } = useSettings();
  const { data: list, mutate } = useSWR("notes-list", () => api.notesList());
  const [text, setText] = useState("");
  const [nepali, setNepali] = useState(false);
  const [target, setTarget] = useState(TODAY);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const input = useRef<HTMLInputElement>(null);

  const notes = list?.notes ?? [];
  const daily = list?.folders.find((folder) => folder.role === "daily")?.id;
  const others = [
    ...notes.filter((note) => note.pinned),
    ...notes.filter((note) => !note.pinned && note.folderId !== daily),
  ].slice(0, TARGETS);
  const targets = [TODAY, ...others.map((note) => note.id)];

  // Each time it's brought up: empty, aimed at today, with the cursor in it.
  const reset = useCallback(() => {
    setText("");
    setTarget(TODAY);
    setError(null);
    void mutate();
    window.setTimeout(() => input.current?.focus(), 0);
  }, [mutate]);

  useEffect(() => {
    reset();
    let stop: (() => void) | undefined;
    let live = true;
    import("@tauri-apps/api/event")
      .then(({ listen }) => listen(SHOWN, reset))
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      })
      .catch(() => {});
    const refocus = () => input.current?.focus();
    window.addEventListener("focus", refocus);
    return () => {
      live = false;
      stop?.();
      window.removeEventListener("focus", refocus);
    };
  }, [reset]);

  const change = (value: string) => {
    setText(value);
    setError(null);
    if (!nepali || !WORD_END.test(value)) return;
    api
      .notesTransliterate(value, false)
      .then((turned) => setText((current) => (current === value ? turned : current)))
      .catch(() => {});
  };

  const save = async () => {
    const value = text.trim();
    if (!value || busy) return;
    setBusy(true);
    try {
      const finished = nepali ? await api.notesTransliterate(value, true) : value;
      if (target === TODAY) await api.notesJot(finished);
      else await api.notesAddLine(target, finished);
      track("action.quick-note-save");
      setText("");
      await api.quickNoteHide();
    } catch (failure) {
      setError(String(failure));
    } finally {
      setBusy(false);
    }
  };

  const step = (by: number) => {
    const at = Math.max(0, targets.indexOf(target));
    setTarget(targets[(at + by + targets.length) % targets.length] ?? TODAY);
  };

  const label = (id: string) =>
    id === TODAY
      ? t("notes.quick-today")
      : notes.find((note) => note.id === id)?.title || t("notes.untitled");

  return (
    <div className="quick-note" data-tauri-drag-region>
      <div className="quick-note__line">
        <Icon name="pencil" className="size-3.5 shrink-0 text-accent-mark" />
        <input
          ref={input}
          type="text"
          value={text}
          maxLength={LIMITS.NOTE}
          onChange={(event) => change(event.target.value)}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing) return;
            if (event.key === "Enter") {
              event.preventDefault();
              void save();
            } else if (event.key === "Escape") {
              event.preventDefault();
              void api.quickNoteHide();
            } else if (event.key === "Tab") {
              event.preventDefault();
              step(event.shiftKey ? -1 : 1);
            }
          }}
          placeholder={nepali ? t("notes.jot-placeholder-ne") : t("notes.quick-placeholder")}
          aria-label={t("notes.quick-note")}
          className="min-w-0 flex-1 bg-transparent text-[14px] outline-none placeholder:text-text-muted"
        />
        <NepaliToggle
          on={nepali}
          onToggle={() => {
            setNepali((on) => !on);
            input.current?.focus();
          }}
        />
      </div>
      <div className="quick-note__targets">
        <span className="quick-note__to">{t("notes.quick-to")}</span>
        {targets.map((id) => (
          <button
            type="button"
            key={id}
            aria-pressed={id === target}
            className="quick-note__target"
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => setTarget(id)}
          >
            {label(id)}
          </button>
        ))}
      </div>
      <div className="quick-note__foot">
        {error ? (
          <span className="text-[11px] text-negative">{error}</span>
        ) : (
          <span>{t("notes.quick-hint")}</span>
        )}
      </div>
    </div>
  );
}

import { useState } from "react";
import useSWR from "swr";
import { Icon } from "../../../shared/components/icon";
import type { Toast } from "../../../shared/components/toast";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { LIMITS } from "../../../shared/lib/limits";
import { track } from "../../../shared/lib/usage";
import type { NoteTask } from "../../../types/api/NoteTask";
import { useNotesChanged } from "../_lib/use-note-editing";

/** How long a ticked item stays, struck through, before it leaves the list:
 * long enough to see it happen, and to untick a slip. */
const LEAVE_AFTER_MS = 1200;

/** An `@word` in what's typed into the add box. */
const AT_WORD = /(^|\s)@([\p{L}\p{M}]+)(?=\s|$)/gu;

/** The key a task is known by in this list. */
const keyOf = (task: NoteTask) => `${task.noteId}:${task.line}`;

/** The open items, by when they're due. Off, nothing is asked of the shell. */
export function useNoteTasks(enabled = true) {
  const { data, mutate } = useSWR(enabled ? "notes-tasks" : null, () => api.notesTasks());
  useNotesChanged(() => void mutate());
  return { tasks: data, refresh: () => void mutate() };
}

/**
 * Every open checklist item across the notes, by when it's due. The note is
 * each item's one copy: ticking here ticks it there, and opening one opens its
 * note at its line. The shell reads the items and their `@dates`; this list
 * never works out a date.
 */
export function NoteTasks({
  folderName,
  onOpen,
  onToast,
}: {
  /** A folder's name by id, or null for none to show. */
  folderName: (id: string) => string | null;
  onOpen: (noteId: string, line: number) => void;
  onToast: (toast: Toast) => void;
}) {
  const { t } = useSettings();
  const { tasks, refresh } = useNoteTasks();
  /** Ticked here and on their way out. */
  const [ticked, setTicked] = useState<Set<string>>(() => new Set());

  const toggle = async (task: NoteTask) => {
    const key = keyOf(task);
    const tick = !ticked.has(key);
    setTicked((current) => {
      const next = new Set(current);
      if (tick) next.add(key);
      else next.delete(key);
      return next;
    });
    try {
      await api.notesTaskToggle(task.noteId, task.line, task.text);
      if (tick) track("action.note-task-tick");
      window.setTimeout(() => {
        setTicked((current) => {
          const next = new Set(current);
          next.delete(key);
          return next;
        });
        refresh();
      }, LEAVE_AFTER_MS);
    } catch (error) {
      setTicked((current) => {
        const next = new Set(current);
        next.delete(key);
        return next;
      });
      refresh();
      onToast({ text: String(error) });
    }
  };

  const groups = groupTasks(tasks ?? []);

  return (
    <div className="notes-tasks">
      <AddTask onAdded={refresh} onToast={onToast} />
      {tasks && tasks.length === 0 && (
        <p className="notes-tasks__empty">{t("notes.tasks-empty")}</p>
      )}
      {groups.map((group) => (
        <section key={group.key}>
          <h3 className={`notes-group-label${group.key === "overdue" ? " is-overdue" : ""}`}>
            {group.label}
          </h3>
          <ul>
            {group.tasks.map((task) => {
              const key = keyOf(task);
              const done = ticked.has(key);
              const folder = folderName(task.folderId);
              return (
                <li key={key} className={`notes-task${done ? " is-done" : ""}`}>
                  <input
                    type="checkbox"
                    className="notes-task__check"
                    checked={done}
                    onChange={() => void toggle(task)}
                    aria-label={task.text}
                  />
                  <button
                    type="button"
                    className="notes-task__body"
                    onClick={() => onOpen(task.noteId, task.line)}
                    title={t("notes.task-open")}
                  >
                    <span className="notes-task__text">{task.text || t("notes.untitled")}</span>
                    <span className="notes-task__from">
                      {folder && (
                        <>
                          <Icon name="folder" className="size-2.5 shrink-0" />
                          <span className="truncate">{folder}</span>
                          <span aria-hidden="true">·</span>
                        </>
                      )}
                      <span className="truncate">{task.noteTitle || t("notes.untitled")}</span>
                    </span>
                  </button>
                  {task.dueLabel && (
                    <span
                      className={`notes-task__due${task.group === "overdue" ? " is-overdue" : ""}`}
                    >
                      {task.dueLabel}
                    </span>
                  )}
                </li>
              );
            })}
          </ul>
        </section>
      ))}
    </div>
  );
}

/** The items under their headings, in the shell's order. */
function groupTasks(tasks: NoteTask[]) {
  const groups: { key: string; label: string; tasks: NoteTask[] }[] = [];
  for (const task of tasks) {
    const last = groups.at(-1);
    if (last && last.key === task.group) last.tasks.push(task);
    else groups.push({ key: task.group, label: task.groupLabel, tasks: [task] });
  }
  return groups;
}

/** A new item, into today's note: the Tasks list keeps nothing of its own. */
function AddTask({ onAdded, onToast }: { onAdded: () => void; onToast: (toast: Toast) => void }) {
  const { t } = useSettings();
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);

  const add = async () => {
    const value = text.trim();
    if (!value || busy) return;
    setBusy(true);
    try {
      // `@tomorrow` means nothing once tomorrow has passed: written down as
      // the day it is.
      let line = value;
      for (const match of [...value.matchAll(AT_WORD)]) {
        const word = match[2] ?? "";
        const date = await api.notesDueWords(word);
        if (date) line = line.replace(`@${word}`, `@${date}`);
      }
      await api.notesJot(`[] ${line}`);
      track("action.note-task-add");
      setText("");
      onAdded();
      onToast({ text: t("notes.task-added") });
    } catch {
      onToast({ text: t("notes.save-failed") });
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className={`notes-jot field-shell${text ? " is-active" : ""}`}>
      <Icon name="plus" className="size-3 shrink-0 text-accent-mark" />
      <input
        type="text"
        value={text}
        maxLength={LIMITS.NOTE}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.nativeEvent.isComposing) void add();
        }}
        placeholder={t("notes.task-placeholder")}
        aria-label={t("notes.task-placeholder")}
        className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-text-muted"
      />
      {text.trim() && (
        <button type="button" onClick={() => void add()} className="notes-jot__add" disabled={busy}>
          {t("notes.add")}
        </button>
      )}
    </div>
  );
}

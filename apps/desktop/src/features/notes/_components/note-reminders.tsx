import { useState } from "react";
import { BsDateField } from "../../../shared/components/bs-date-field";
import { Icon } from "../../../shared/components/icon";
import { Menu, MenuItem } from "../../../shared/components/menu";
import { TimeField } from "../../../shared/components/time-field";
import { useSettings } from "../../../shared/context/settings-context";
import { clockText } from "../../../shared/lib/clock-format";
import type { NoteReminder } from "../../../types/api/NoteReminder";

export type RemindWhen = "hour" | "evening" | "tomorrow" | "custom";

export interface RemindChoice {
  when: RemindWhen;
  date?: string;
  time?: string;
  /** The line it's about, or none for the whole note. */
  line?: string;
}

/** `Tomorrow, 9:00 AM` or `Push 5, 2083, 18:00`, in the user's clock. */
export function useReminderText() {
  const { t, numerals, clock24 } = useSettings();
  return (reminder: NoteReminder) => {
    const day =
      reminder.day === "today"
        ? t("notes.remind-today")
        : reminder.day === "tomorrow"
          ? t("notes.remind-tomorrow")
          : reminder.dateLabel;
    return `${day}, ${clockText({ hour: reminder.hour, minute: reminder.minute }, numerals, clock24)}`;
  };
}

/** Today as a Gregorian ISO date, the wire format the date field speaks. */
function todayIso(): string {
  const now = new Date();
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
}

/**
 * "Remind me": three common times, or a day and time of your own. With the
 * cursor on a line, the reminder can be about just that line, which is what
 * a checklist item wants.
 */
export function RemindMenu({
  line,
  onPick,
  onClose,
}: {
  /** The line the cursor is on, plain, if it has words. */
  line: string | null;
  onPick: (choice: RemindChoice) => void;
  onClose: () => void;
}) {
  const { t, numerals, clock24 } = useSettings();
  const [onLine, setOnLine] = useState(line !== null);
  const [custom, setCustom] = useState(false);
  const [date, setDate] = useState(todayIso);
  const [time, setTime] = useState("09:00");
  const pick = (choice: RemindChoice) =>
    onPick({ ...choice, line: onLine && line ? line : undefined });
  const at = (hour: number) => clockText({ hour, minute: 0 }, numerals, clock24);

  return (
    <Menu onClose={onClose}>
      <p className="notes-menu__label">{t("notes.remind-me")}</p>
      {line && (
        <label className="notes-remind__line">
          <input
            type="checkbox"
            checked={onLine}
            onChange={(event) => setOnLine(event.target.checked)}
          />
          <span className="truncate">
            {t("notes.remind-line")} <b>{line}</b>
          </span>
        </label>
      )}
      {custom ? (
        <div className="notes-remind__custom">
          <BsDateField label={t("notes.remind-day")} value={date} onChange={setDate} />
          <TimeField value={time} ariaLabel={t("notes.remind-time")} onChange={setTime} />
          <button
            type="button"
            className="notes-remind__set"
            onClick={() => pick({ when: "custom", date, time })}
          >
            {t("notes.remind-set")}
          </button>
        </div>
      ) : (
        <>
          <MenuItem label={t("notes.remind-hour")} onClick={() => pick({ when: "hour" })} />
          <MenuItem
            label={t("notes.remind-evening").replace("{time}", at(18))}
            onClick={() => pick({ when: "evening" })}
          />
          <MenuItem
            label={t("notes.remind-morning").replace("{time}", at(9))}
            onClick={() => pick({ when: "tomorrow" })}
          />
          <MenuItem label={t("notes.remind-pick")} onClick={() => setCustom(true)} />
        </>
      )}
    </Menu>
  );
}

/** A note's reminders still to come, each one click from gone. */
export function ReminderChips({
  reminders,
  onRemove,
}: {
  reminders: NoteReminder[];
  onRemove: (id: string) => void;
}) {
  const { t } = useSettings();
  const text = useReminderText();
  if (reminders.length === 0) return null;
  return (
    <div className="notes-reminders">
      {reminders.map((reminder) => (
        <span key={reminder.id} className="notes-reminder">
          <Icon name="bell" className="size-3 shrink-0" />
          <span className="truncate">
            {text(reminder)}
            {reminder.line && <span className="notes-reminder__line"> · {reminder.line}</span>}
          </span>
          <button
            type="button"
            className="notes-reminder__remove"
            aria-label={t("notes.remind-remove")}
            title={t("notes.remind-remove")}
            onClick={() => onRemove(reminder.id)}
          >
            <Icon name="close" className="size-2.5" />
          </button>
        </span>
      ))}
    </div>
  );
}

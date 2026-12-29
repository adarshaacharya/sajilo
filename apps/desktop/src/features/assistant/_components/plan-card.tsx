import { type ReactNode, useState } from "react";
import { BsDateField } from "../../../shared/components/bs-date-field";
import { CONTROL } from "../../../shared/components/control";
import { Icon } from "../../../shared/components/icon";
import { Select } from "../../../shared/components/select";
import { TimeField } from "../../../shared/components/time-field";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { LIMITS } from "../../../shared/lib/limits";
import type { AssistantPlan } from "../../../types/api/AssistantPlan";
import type { AssistantPlanPart } from "../../../types/api/AssistantPlanPart";
import { REMINDERS, REPEATS } from "../../calendar/_components/day-plan-section";
import { dayNote, dayTitle, saidDay, timeTitle } from "../_lib/day-text";
import { spoken } from "../_lib/spoken";
import { useDays } from "../_lib/use-days";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import type { SayYes } from "./change-card";

const NO_REMINDER = "none";
/** Offered when a plan came without a time and one is wanted. */
const FIRST_TIME = { hour: 9, minute: 0 };

const pad = (value: number) => String(value).padStart(2, "0");

type Line = "what" | AssistantPlanPart;

/**
 * What was understood, clear enough that a wrong name, day or time is seen at
 * a glance. Any line opens to be put right, and one that wasn't said clearly
 * asks to be looked at until it has been. The keyboard is left off Save on
 * purpose: a second Enter would save a plan nobody had read.
 */
export function PlanCard({
  plan: understood,
  check,
  busy,
  onYes,
  onCancel,
}: {
  plan: AssistantPlan;
  check: AssistantPlanPart[];
  busy: boolean;
  onYes: SayYes;
  onCancel: () => void;
}) {
  const settings = useWords();
  const { t } = settings;
  const [plan, setPlan] = useState(understood);
  const [open, setOpen] = useState<Line | null>(null);
  const [unchecked, setUnchecked] = useState<Line[]>(check);
  const change = (next: Partial<AssistantPlan>) => setPlan((now) => ({ ...now, ...next }));
  const found = useDays([plan.date]);
  const day = found?.days[0];
  // Asks. Only a press saves it, whatever is answered aloud.
  useSaid(
    found && day ? spoken.savePlan(plan.title, saidDay(day, found.todayIso), plan.time) : null,
  );

  const pickDay = (iso: string) => {
    const [y, m, d] = iso.split("-").map(Number);
    if (!y || !m || !d) return;
    api
      .adToBs(y, m, d)
      .then((picked) => {
        change({ date: picked.nepali });
        setOpen(null);
      })
      .catch(() => {});
  };

  const title = plan.title.trim();
  const dayText = found && day ? dayTitle(day, found.todayIso, settings) : "…";
  const timeText = plan.time ? timeTitle(plan.time, settings) : null;
  const reminder = REMINDERS.find((item) => item.id === plan.reminder);
  const reminderText = !reminder
    ? t("assistant.no-reminder")
    : reminder.id === 0
      ? t("assistant.reminder-then")
      : `${t("planner.reminder")}: ${t(reminder.labelKey)}`;
  const repeat = REPEATS.find((item) => item.id === plan.recurrence);
  const line = (id: Line) => ({
    open: open === id,
    unsure: unchecked.includes(id),
    onToggle: () => {
      setOpen((now) => (now === id ? null : id));
      setUnchecked((now) => now.filter((other) => other !== id));
    },
  });

  return (
    <section aria-label={t("assistant.save-plan")}>
      <h1 className="assistant__title" aria-live="polite">
        {t("assistant.save-plan")}
      </h1>
      <div className="mt-1.5">
        <Detail label={t("assistant.what")} value={title || "…"} {...line("what")}>
          <input
            type="text"
            value={plan.title}
            maxLength={LIMITS.TITLE}
            // biome-ignore lint/a11y/noAutofocus: the line was opened to type in
            autoFocus
            onChange={(event) => change({ title: event.target.value })}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return;
              if (event.key !== "Enter" && event.key !== "Escape") return;
              event.preventDefault();
              setOpen(null);
            }}
            aria-label={t("assistant.what")}
            className={CONTROL}
          />
        </Detail>
        <Detail
          label={t("assistant.day")}
          value={dayText}
          note={found && day ? dayNote(day, found.todayIso, settings) : undefined}
          {...line("day")}
        >
          <BsDateField label="" value={day?.gregorian ?? ""} onChange={pickDay} />
        </Detail>
        <Detail
          label={t("assistant.time")}
          value={timeText ?? t("planner.no-time")}
          note={plan.time ? reminderText : undefined}
          {...line("time")}
          onToggle={() => {
            if (!plan.time) change({ time: FIRST_TIME, reminder: 0 });
            line("time").onToggle();
          }}
        >
          {plan.time && (
            <>
              <TimeField
                value={`${pad(plan.time.hour)}:${pad(plan.time.minute)}`}
                ariaLabel={t("assistant.time")}
                onChange={(value) => {
                  const [hour = 0, minute = 0] = value.split(":").map(Number);
                  change({ time: { hour, minute } });
                }}
              />
              <p className="assistant__muted mt-2.5 mb-1">{t("planner.reminder")}</p>
              <Select
                ariaLabel={t("planner.reminder")}
                value={plan.reminder === null ? NO_REMINDER : String(plan.reminder)}
                onChange={(value) =>
                  change({ reminder: value === NO_REMINDER ? null : Number(value) })
                }
                options={[
                  { id: NO_REMINDER, label: t("assistant.no-reminder") },
                  ...REMINDERS.map((item) => ({ id: String(item.id), label: t(item.labelKey) })),
                ]}
              />
            </>
          )}
        </Detail>
        {(understood.recurrence !== "none" || check.includes("repeat")) && (
          <Detail
            label={t("planner.repeat")}
            value={repeat ? t(repeat.labelKey) : ""}
            {...line("repeat")}
          >
            <Select
              ariaLabel={t("planner.repeat")}
              value={plan.recurrence}
              onChange={(recurrence) => {
                change({ recurrence });
                setOpen(null);
              }}
              options={REPEATS.map((item) => ({ id: item.id, label: t(item.labelKey) }))}
            />
          </Detail>
        )}
      </div>
      <div className="assistant__bar justify-end">
        <button type="button" disabled={busy} onClick={onCancel} className="assistant__quiet">
          {t("assistant.dont-save")}
        </button>
        <button
          type="button"
          disabled={!title || busy || !day}
          className="assistant__gold assistant__gold--wide"
          onClick={() =>
            onYes(
              { kind: "savePlan", plan: { ...plan, title } },
              {
                title: t("assistant.saved").replace("{when}", dayText),
                said: spoken.saved,
                about: [title, timeText].filter(Boolean).join(" · "),
                undone: t("assistant.undone"),
              },
            )
          }
        >
          {t("assistant.save")}
        </button>
      </div>
    </section>
  );
}

/** One thing that was understood: read large, pressed to be put right. */
function Detail({
  label,
  value,
  note,
  open,
  unsure,
  onToggle,
  children,
}: {
  label: string;
  value: string;
  note?: string;
  open: boolean;
  unsure: boolean;
  onToggle: () => void;
  children: ReactNode;
}) {
  const { t } = useSettings();
  return (
    <div>
      <button
        type="button"
        className="assistant__detail-line"
        onClick={onToggle}
        aria-expanded={open}
        title={t("assistant.fix")}
      >
        <span>{label}</span>
        <span className="min-w-0">
          <span className="assistant__detail-value">{value}</span>
          {note && <span className="assistant__note">{note}</span>}
          {unsure && <span className="assistant__check">{t("assistant.check")}</span>}
        </span>
        <Icon name={open ? "checkmark" : "pencil"} className="size-3.5 shrink-0" />
      </button>
      {open && <div className="assistant__field">{children}</div>}
    </div>
  );
}

import { useState } from "react";
import { BsDateField } from "../../../shared/components/bs-date-field";
import { CONTROL } from "../../../shared/components/control";
import { Icon, type IconName } from "../../../shared/components/icon";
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
import { Action, Foot } from "./foot";
import { UNSURE, WHAT, WHAT_NAME } from "./styles";

const NO_REMINDER = "none";
/** Offered when a plan came without a time and one is wanted. */
const FIRST_TIME = { hour: 9, minute: 0 };

const pad = (value: number) => String(value).padStart(2, "0");

type Line = "what" | "reminder" | AssistantPlanPart;

/**
 * What was understood, clear enough that a wrong name, day or time is seen at
 * a glance. Any part opens to be put right, and one that wasn't said clearly
 * asks to be looked at until it has been. Save isn't on a plain Enter; see
 * `Key`.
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
      : t(reminder.labelKey);
  const repeat = REPEATS.find((item) => item.id === plan.recurrence);
  const line = (id: Line) => ({
    open: open === id,
    unsure: unchecked.includes(id),
    onToggle: () => {
      setOpen((now) => (now === id ? null : id));
      setUnchecked((now) => now.filter((other) => other !== id));
    },
  });

  const confirm = () =>
    onYes(
      { kind: "savePlan", plan: { ...plan, title } },
      {
        title: t("assistant.saved").replace("{when}", dayText),
        said: spoken.saved,
        about: [title, timeText].filter(Boolean).join(" · "),
        undone: t("assistant.undone"),
      },
    );

  return (
    <section aria-label={t("assistant.save-plan")}>
      <h1 className="text-text-secondary" aria-live="polite">
        {t("assistant.new-plan")}
      </h1>
      {open === "what" ? (
        <input
          type="text"
          value={plan.title}
          maxLength={LIMITS.TITLE}
          // biome-ignore lint/a11y/noAutofocus: the line was opened to type in
          autoFocus
          onChange={(event) => change({ title: event.target.value })}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing) return;
            if (event.metaKey || event.ctrlKey) return;
            if (event.key !== "Enter" && event.key !== "Escape") return;
            event.preventDefault();
            setOpen(null);
          }}
          aria-label={t("assistant.what")}
          className={`${CONTROL} my-1`}
        />
      ) : (
        <button
          type="button"
          className={`${WHAT} ${WHAT_NAME} ${unchecked.includes("what") ? UNSURE : ""}`}
          onClick={line("what").onToggle}
          title={t("assistant.fix")}
        >
          {title || "…"}
        </button>
      )}
      <div className="mt-1.5 flex flex-wrap gap-2">
        <Pill icon="calendar" label={t("assistant.day")} value={dayText} {...line("day")} />
        <Pill
          icon="clock"
          label={t("assistant.time")}
          value={timeText ?? t("planner.no-time")}
          {...line("time")}
          onToggle={() => {
            if (!plan.time) change({ time: FIRST_TIME, reminder: 0 });
            line("time").onToggle();
          }}
        />
        {plan.time && (
          <Pill
            icon={plan.reminder === null ? "bellOff" : "bell"}
            label={t("planner.reminder")}
            value={reminderText}
            open={open === "reminder"}
            unsure={false}
            onToggle={() => setOpen((now) => (now === "reminder" ? null : "reminder"))}
          />
        )}
        {(understood.recurrence !== "none" || check.includes("repeat")) && (
          <Pill
            icon="refresh"
            label={t("planner.repeat")}
            value={repeat ? t(repeat.labelKey) : ""}
            {...line("repeat")}
          />
        )}
      </div>
      {open === "day" && (
        <div className="assistant__field">
          <BsDateField label="" value={day?.gregorian ?? ""} onChange={pickDay} />
        </div>
      )}
      {open === "time" && plan.time && (
        <div className="assistant__field">
          <TimeField
            value={`${pad(plan.time.hour)}:${pad(plan.time.minute)}`}
            ariaLabel={t("assistant.time")}
            onChange={(value) => {
              const [hour = 0, minute = 0] = value.split(":").map(Number);
              change({ time: { hour, minute } });
            }}
          />
        </div>
      )}
      {open === "reminder" && (
        <div className="assistant__field">
          <Select
            ariaLabel={t("planner.reminder")}
            value={plan.reminder === null ? NO_REMINDER : String(plan.reminder)}
            onChange={(value) => {
              change({ reminder: value === NO_REMINDER ? null : Number(value) });
              setOpen(null);
            }}
            options={[
              { id: NO_REMINDER, label: t("assistant.no-reminder") },
              ...REMINDERS.map((item) => ({ id: String(item.id), label: t(item.labelKey) })),
            ]}
          />
        </div>
      )}
      {open === "repeat" && (
        <div className="assistant__field">
          <Select
            ariaLabel={t("planner.repeat")}
            value={plan.recurrence}
            onChange={(recurrence) => {
              change({ recurrence });
              setOpen(null);
            }}
            options={REPEATS.map((item) => ({ id: item.id, label: t(item.labelKey) }))}
          />
        </div>
      )}
      {/* Both calendars' dates: a day a week off looks the same without. */}
      {found && day && (
        <p className="text-text-muted mt-2">
          {unchecked.length > 0 && (
            <span className="font-semibold text-accent-mark">{t("assistant.check")} </span>
          )}
          {dayNote(day, found.todayIso, settings)}
        </p>
      )}
      <Foot>
        <Action
          label={t("assistant.dont-save")}
          shortcut="escape"
          disabled={busy}
          onPress={onCancel}
        />
        <Action
          label={t("assistant.save")}
          shortcut="save"
          tone="gold"
          disabled={!title || busy || !day}
          onPress={confirm}
        />
      </Foot>
    </section>
  );
}

/** One thing that was understood: pressed to be put right. */
function Pill({
  icon,
  label,
  value,
  open,
  unsure,
  onToggle,
}: {
  icon: IconName;
  label: string;
  value: string;
  open: boolean;
  unsure: boolean;
  onToggle: () => void;
}) {
  const { t } = useSettings();
  return (
    <button
      type="button"
      className={`inline-flex h-[34px] items-center gap-[7px] rounded-[9px] bg-text/8 px-3 text-[13px] font-medium hover:bg-text/14 aria-expanded:bg-text/14 ${unsure ? UNSURE : ""}`}
      onClick={onToggle}
      aria-expanded={open}
      aria-label={`${label}: ${value}. ${t("assistant.fix")}`}
      title={t("assistant.fix")}
    >
      <Icon name={icon} className="size-3.5 shrink-0" />
      {value}
    </button>
  );
}

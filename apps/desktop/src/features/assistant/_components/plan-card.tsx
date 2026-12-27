import { type ReactNode, useEffect, useRef, useState } from "react";
import { BsDateField } from "../../../shared/components/bs-date-field";
import { CONTROL } from "../../../shared/components/control";
import { Icon, type IconName } from "../../../shared/components/icon";
import { Select } from "../../../shared/components/select";
import { TimeField } from "../../../shared/components/time-field";
import { useSettings } from "../../../shared/context/settings-context";
import { clockText } from "../../../shared/lib/clock-format";
import { api, type Conversion, type DayPlan } from "../../../shared/lib/ipc";
import { LIMITS } from "../../../shared/lib/limits";
import { daysBetween, relativeText } from "../../../shared/lib/relative-day";
import type { AssistantPlan } from "../../../types/api/AssistantPlan";
import { REMINDERS, REPEATS } from "../../calendar/_components/day-plan-section";
import { adText, weekdayText } from "../_lib/day-text";

const NO_REMINDER = "none";
/** Offered when a plan came without a time and one is wanted. */
const FIRST_TIME = { hour: 9, minute: 0 };

const pad = (value: number) => String(value).padStart(2, "0");

/**
 * What was understood, laid out to be checked before anything is saved: the
 * day is written out in full, since a wrong day is the mistake that costs
 * most, and every line can be changed here. Enter saves.
 */
export function PlanCard({
  plan: understood,
  onSaved,
  onCancel,
}: {
  plan: AssistantPlan;
  /** Saved, with when it is for in words. */
  onSaved: (plan: DayPlan, when: string) => void;
  onCancel: () => void;
}) {
  const settings = useSettings();
  const { t, numerals, clock24 } = settings;
  const [plan, setPlan] = useState(understood);
  const [day, setDay] = useState<Conversion | null>(null);
  const [todayIso, setTodayIso] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const saveButton = useRef<HTMLButtonElement>(null);
  const change = (next: Partial<AssistantPlan>) => setPlan((now) => ({ ...now, ...next }));

  const { year, month, day: dayOfMonth } = plan.date;
  useEffect(() => {
    let live = true;
    Promise.all([api.bsToAd(year, month, dayOfMonth), api.today()])
      .then(([found, today]) => {
        if (!live) return;
        setDay(found);
        setTodayIso(today.gregorian);
      })
      .catch((cause) => live && setError(String(cause)));
    return () => {
      live = false;
    };
  }, [year, month, dayOfMonth]);

  // On Save as soon as the day is known, so Enter saves without the mouse.
  // Once only: after that the keyboard is wherever the user put it.
  const ready = day !== null;
  useEffect(() => {
    if (ready) saveButton.current?.focus();
  }, [ready]);

  const pickDay = (iso: string) => {
    const [y, m, d] = iso.split("-").map(Number);
    if (!y || !m || !d) return;
    api
      .adToBs(y, m, d)
      .then((found) => change({ date: found.nepali }))
      .catch((cause) => setError(String(cause)));
  };

  const relative =
    day && todayIso ? relativeText(daysBetween(todayIso, day.gregorian), t, numerals) : "";
  const when = [relative, plan.time && clockText(plan.time, numerals, clock24)]
    .filter(Boolean)
    .join(", ");
  const title = plan.title.trim();

  const save = async () => {
    if (!title || busy || !day) return;
    setBusy(true);
    setError(null);
    const saved: DayPlan = {
      id: crypto.randomUUID(),
      date: plan.date,
      title,
      time: plan.time,
      reminder: plan.time ? plan.reminder : null,
      note: "",
      recurrence: plan.recurrence,
      createdAt: new Date().toISOString(),
      done: [],
    };
    try {
      await api.savePlan(saved);
      onSaved(saved, when);
    } catch (cause) {
      setError(String(cause));
      setBusy(false);
    }
  };

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <div className="assistant__card">
        <h1 className="assistant__title">{t("assistant.save-plan")}</h1>
        <p className="assistant__when" aria-live="polite">
          {day ? `${when} · ${weekdayText(day, settings)}, ${adText(day)}` : "…"}
        </p>
        <div className="mt-2">
          <Row icon="pencil" label={t("assistant.what")}>
            <input
              type="text"
              value={plan.title}
              maxLength={LIMITS.TITLE}
              onChange={(event) => change({ title: event.target.value })}
              aria-label={t("assistant.what")}
              className={CONTROL}
            />
          </Row>
          <Row icon="calendar" label={t("assistant.day")}>
            <BsDateField label="" value={day?.gregorian ?? ""} onChange={pickDay} />
          </Row>
          <Row icon="clock" label={t("assistant.time")}>
            {plan.time ? (
              <TimeField
                value={`${pad(plan.time.hour)}:${pad(plan.time.minute)}`}
                ariaLabel={t("assistant.time")}
                onChange={(value) => {
                  const [hour = 0, minute = 0] = value.split(":").map(Number);
                  change({ time: { hour, minute } });
                }}
              />
            ) : (
              <button
                type="button"
                className="btn-ghost text-[11px] text-accent-mark"
                onClick={() => change({ time: FIRST_TIME, reminder: 0 })}
              >
                {t("assistant.add-time")}
              </button>
            )}
          </Row>
          {plan.time && (
            <Row icon="bell" label={t("planner.reminder")}>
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
            </Row>
          )}
          {understood.recurrence !== "none" && (
            <Row icon="rotate" label={t("planner.repeat")}>
              <Select
                ariaLabel={t("planner.repeat")}
                value={plan.recurrence}
                onChange={(recurrence) => change({ recurrence })}
                options={REPEATS.map((item) => ({ id: item.id, label: t(item.labelKey) }))}
              />
            </Row>
          )}
        </div>
      </div>
      <div className="mt-3 flex items-center gap-2">
        <button
          ref={saveButton}
          type="submit"
          disabled={!title || busy || !day}
          className="assistant__btn assistant__btn--main"
        >
          {t("assistant.save")}
          <kbd className="assistant__btn-key">Enter</kbd>
        </button>
        <button type="button" onClick={onCancel} className="assistant__btn">
          {t("assistant.cancel")}
          <kbd className="assistant__btn-key">Esc</kbd>
        </button>
        {error && <p className="min-w-0 flex-1 truncate text-[11px] text-negative">{error}</p>}
      </div>
    </form>
  );
}

function Row({ icon, label, children }: { icon: IconName; label: string; children: ReactNode }) {
  return (
    <div className="assistant__row">
      <Icon name={icon} className="size-3.5 shrink-0 text-text-muted" />
      <span className="assistant__row-label">{label}</span>
      <div className="assistant__field">{children}</div>
    </div>
  );
}

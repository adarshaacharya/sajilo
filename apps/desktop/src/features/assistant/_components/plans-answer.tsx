import { useEffect, useState } from "react";
import { api, type Conversion, type DayPlan, type UpcomingEvent } from "../../../shared/lib/ipc";
import { digits } from "../../../shared/lib/numerals";
import { relativeText } from "../../../shared/lib/relative-day";
import type { NepaliDate } from "../../../types/api/NepaliDate";
import { dayNote, dayTitle, saidDay, timeTitle } from "../_lib/day-text";
import { foundDay, foundTime, nothing } from "../_lib/found";
import { spoken } from "../_lib/spoken";
import { useDays } from "../_lib/use-days";
import { useHolidayName } from "../_lib/use-holiday-name";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { AnswerCard, Nothing } from "./answers";
import { Checking } from "./checking";
import { ROW, ROW_NAME } from "./styles";

/** The next day off that isn't simply a Saturday. */
export function HolidayAnswer() {
  const words = useWords();
  const { t, numerals } = words;
  const [next, setNext] = useState<UpcomingEvent | null>();
  useEffect(() => {
    let live = true;
    api
      .nextHoliday()
      .then((found) => live && setNext(found))
      .catch(() => live && setNext(null));
    return () => {
      live = false;
    };
  }, []);
  const found = useDays(next ? [next.date] : []);
  const day = found?.days[0];
  useSaid(
    next === null
      ? spoken.festivalUnknown
      : next && found && day
        ? spoken.nextHoliday(next.name, saidDay(day, found.todayIso))
        : null,
    next
      ? { title: next.name, date: foundDay(next.date) }
      : nothing("the calendar has no date for it"),
  );
  const called = useHolidayName(next?.name);
  const about = t("assistant.next-holiday");
  if (next === null) return <Nothing about={about} text={t("assistant.festival-unknown")} />;
  if (!next || !found || !day)
    return <Checking about={about} doing={t("assistant.doing-calendar")} />;
  return (
    <AnswerCard
      about={`${about} · ${called}`}
      answer={dayTitle(day, found.todayIso, words)}
      note={[
        next.days_away > 1 && relativeText(next.days_away, t, numerals),
        dayNote(day, found.todayIso, words),
      ]
        .filter(Boolean)
        .join(" · ")}
    />
  );
}

/** As many as are read at a glance; the page has the rest. */
const SHOWN = 4;

interface Row {
  plan: DayPlan;
  /** Null where every plan is on the day asked for. */
  date: NepaliDate | null;
}

/** What is planned on a day, or next, and not ticked off yet. */
export function PlansAnswer({ date }: { date: NepaliDate | null }) {
  const words = useWords();
  const { t, numerals } = words;
  const [rows, setRows] = useState<Row[] | null>(null);
  const [failed, setFailed] = useState(false);
  useEffect(() => {
    let live = true;
    const load = async (): Promise<Row[]> => {
      if (!date) {
        const upcoming = await api.upcomingPlans();
        return upcoming
          .filter((each) => each.days_away >= 0)
          .map((each) => ({ plan: each.plan, date: each.date }));
      }
      const plans = await api.plansForDay(date.year, date.month, date.day);
      return plans
        .filter((plan) => !plan.done.some((day) => same(day, date)))
        .sort((one, other) => minutes(one) - minutes(other))
        .map((plan) => ({ plan, date: null }));
    };
    load()
      .then((found) => live && setRows(found))
      .catch(() => live && setFailed(true));
    return () => {
      live = false;
    };
  }, [date]);

  const shown = rows?.slice(0, SHOWN) ?? [];
  const dates = date ? [date] : shown.flatMap((row) => (row.date ? [row.date] : []));
  const found = useDays(dates);
  const ready = rows && (dates.length === 0 || found);
  const dayAt = (at: number): Conversion | undefined => found?.days[date ? 0 : at];
  const only = date && dayAt(0);
  useSaid(
    !ready
      ? null
      : spoken.plans(
          only && found ? saidDay(only, found.todayIso) : null,
          rows.length,
          shown.map(({ plan }, at) => {
            const day = date ? undefined : dayAt(at);
            return {
              title: plan.title,
              time: plan.time,
              day: day && found ? saidDay(day, found.todayIso) : null,
            };
          }),
        ),
    {
      items: shown.map((row) => {
        const on = date ?? row.date;
        return {
          title: row.plan.title,
          date: on && foundDay(on),
          time: row.plan.time && foundTime(row.plan.time),
        };
      }),
    },
  );

  const title = t("assistant.your-plans");
  if (failed) return <Nothing about={title} text={t("assistant.failed")} />;
  if (!ready) return <Checking about={title} doing={t("assistant.doing-plans")} />;
  const about = only && found ? `${title} · ${dayTitle(only, found.todayIso, words)}` : title;
  if (rows.length === 0) return <Nothing about={about} text={t("assistant.no-plans")} />;
  const more = rows.length - shown.length;
  return (
    <section aria-live="polite">
      <p className="text-text-secondary">{about}</p>
      <ul className="mt-1.5 flex flex-col">
        {shown.map(({ plan }, at) => {
          const day = date ? undefined : dayAt(at);
          return (
            <li key={`${plan.id}-${day?.gregorian ?? ""}`} className={ROW}>
              <span className={ROW_NAME}>{plan.title}</span>
              <span className="shrink-0 text-text-secondary">
                {[
                  day && found && dayTitle(day, found.todayIso, words),
                  plan.time && timeTitle(plan.time, words),
                ]
                  .filter(Boolean)
                  .join(" · ")}
              </span>
            </li>
          );
        })}
      </ul>
      {more > 0 && (
        <p className="text-text-muted">
          {t("assistant.more-plans").replace("{n}", digits(more, numerals))}
        </p>
      )}
    </section>
  );
}

const same = (one: NepaliDate, other: NepaliDate) =>
  one.year === other.year && one.month === other.month && one.day === other.day;

/** Plans without a time come last. */
const minutes = ({ time }: DayPlan) => (time ? time.hour * 60 + time.minute : 24 * 60);

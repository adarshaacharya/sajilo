/**
 * What the app itself asks of the shell, beside the assistant's window. Its
 * days, and whatever was saved here, are this page's; the rest is the
 * recording that the site's other screens show.
 */
import type { CalendarMonth, DayPlan } from "../../../desktop/src/shared/lib/ipc";
import type { NepaliDate } from "../../../desktop/src/types/api/NepaliDate";
import type { NotesList } from "../../../desktop/src/types/api/NotesList";
import { invoke as recorded } from "../tauri-stub/core";
import { calendar, type Day, dayOn, daysFrom, on, same, todayIso } from "./calendar";
import type { Args } from "./core";
import { kept, revision, setNote, setPlans, TODAYS_NOTE } from "./kept";
import { SILENCE } from "./radio";

const inMonth =
  (year: unknown, month: unknown) =>
  ({ conversion: { nepali } }: Day) =>
    nepali.year === year && nepali.month === month;

async function monthGrid(year: number, month: number): Promise<CalendarMonth | null> {
  const days = (await calendar).days.filter(inMonth(year, month));
  const [first] = days;
  if (!first) return null;
  const today = todayIso();
  const { nepali, nepaliMonthName, weekday } = first.conversion;
  const blank = (at: number) => ({
    id: `blank-${year}-${month}-${at}`,
    date: null,
    adDay: null,
    eventName: null,
    isHoliday: false,
    isToday: false,
    tithi: null,
  });
  return {
    monthName: nepaliMonthName,
    title: `${nepaliMonthName} ${year}`,
    firstDate: nepali,
    days: [
      ...Array.from({ length: weekday }, (_, at) => blank(at)),
      ...days.map(({ conversion, event }) => ({
        id: `${year}-${month}-${conversion.nepali.day}`,
        date: conversion.nepali,
        adDay: Number(conversion.gregorian.slice(-2)),
        eventName: event?.name ?? null,
        isHoliday: Boolean(event?.is_public_holiday || conversion.weeklyHoliday),
        isToday: conversion.gregorian === today,
        tithi: event?.tithi ?? null,
      })),
    ],
  } as CalendarMonth;
}

async function upcoming(limit: number, horizon: number) {
  const today = todayIso();
  return (await calendar).days
    .map(({ conversion, event }) => ({
      date: conversion.nepali,
      gregorian: conversion.gregorian,
      name: event?.name,
      is_public_holiday: event?.is_public_holiday ?? false,
      is_extra_day_off:
        event?.is_public_holiday === true && conversion.weeklyHoliday !== "saturday",
      days_away: daysFrom(today, conversion.gregorian),
    }))
    .filter(({ name, days_away }) => name && days_away >= 0 && days_away <= horizon)
    .slice(0, limit);
}

const dateOf = (args: Args) =>
  ({ year: args?.year, month: args?.month, day: args?.day }) as NepaliDate;

const upcomingPlans = () =>
  Promise.all(
    kept.plans.map(async (plan) => {
      const gregorian = (await on(plan.date))?.conversion.gregorian ?? "";
      return { plan, date: plan.date, gregorian, days_away: daysFrom(todayIso(), gregorian) };
    }),
  );

/** Today's note is called by its day, as `sajilo_core::notes` does. */
async function noteTitle() {
  const { nepali, englishMonthName } = (await dayOn(todayIso()))?.conversion ?? {};
  return nepali ? `${englishMonthName} ${nepali.day}, ${nepali.year}` : "";
}

async function notes(): Promise<NotesList> {
  const list = await recorded<NotesList>("notes_list");
  const { note } = kept;
  if (note.length === 0) return list;
  const now = new Date().toISOString();
  const today = {
    id: TODAYS_NOTE,
    folderId: "daily",
    title: await noteTitle(),
    preview: note.join(" "),
    tags: [],
    openTasks: 0,
    doneTasks: 0,
    pinned: false,
    createdAt: now,
    updatedAt: now,
    group: "today",
    groupLabel: "Today",
    nextReminder: null,
  };
  return {
    ...list,
    folders: list.folders.map((each) => (each.id === "daily" ? { ...each, count: 1 } : each)),
    notes: [today, ...list.notes],
  };
}

/** Logos come from another site, which has no need to hear of every visitor
 * the radio is played to here. */
const withoutLogos = (stations: unknown): unknown =>
  JSON.parse(JSON.stringify(stations), (name, held) => (name === "logoUrl" ? null : held));

export async function answer(command: string, args: Args): Promise<unknown> {
  switch (command) {
    case "month_grid":
      return monthGrid(Number(args?.year), Number(args?.monthNumber));
    case "shift_month": {
      const months = Number(args?.year) * 12 + Number(args?.monthNumber) - 1 + Number(args?.offset);
      const next = { year: Math.floor(months / 12), month: (months % 12) + 1, day: 1 };
      // Past the days it knows it stays where it is.
      return (await on(next)) ? next : { year: args?.year, month: args?.monthNumber, day: 1 };
    }
    case "upcoming_events":
      return upcoming(Number(args?.limit ?? 12), Number(args?.horizonDays ?? 400));
    case "plan_days":
      return kept.plans
        .filter(({ date }) => date.year === args?.year && date.month === args?.month)
        .map(({ date }) => date.day);
    case "plans_for_day":
      return kept.plans.filter(({ date }) => same(date, dateOf(args)));
    case "list_plans":
      return kept.plans;
    case "upcoming_plans_list":
      return upcomingPlans();
    case "save_plan": {
      const plan = args?.plan as DayPlan;
      setPlans((plans) => [...plans.filter(({ id }) => id !== plan.id), plan]);
      return kept.plans;
    }
    case "delete_plan":
      setPlans((plans) => plans.filter(({ id }) => id !== args?.id));
      return kept.plans;
    case "set_plan_done":
      setPlans((plans) =>
        plans.map((plan) => {
          if (plan.id !== args?.id) return plan;
          const others = plan.done.filter((day) => !same(day, dateOf(args)));
          return { ...plan, done: args?.done ? [...others, dateOf(args)] : others };
        }),
      );
      return kept.plans;
    case "notes_list":
      return notes();
    case "notes_jot":
      setNote((lines) => [...lines, String(args?.text)]);
      return TODAYS_NOTE;
    case "notes_open":
      if (args?.id !== TODAYS_NOTE) break;
      return {
        id: TODAYS_NOTE,
        folderId: "daily",
        body: `# ${await noteTitle()}\n\n${kept.note.join("\n\n")}`,
        revision: revision(),
        cursor: null,
        linkedFrom: [],
        reminders: [],
      };
    case "get_stations":
      return withoutLogos(await recorded(command, args));
    case "station_stream":
      return SILENCE;
  }
  return recorded(command, args);
}

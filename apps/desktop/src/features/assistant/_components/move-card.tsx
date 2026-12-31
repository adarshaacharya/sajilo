import type { Conversion } from "../../../shared/lib/ipc";
import { digits } from "../../../shared/lib/numerals";
import { daysBetween } from "../../../shared/lib/relative-day";
import type { AssistantMove } from "../../../types/api/AssistantMove";
import type { CountedFrom } from "../../../types/api/CountedFrom";
import type { PlanTime } from "../../../types/api/PlanTime";
import { dayNote, dayTitle, saidDay, timeTitle } from "../_lib/day-text";
import { spoken } from "../_lib/spoken";
import { useDays } from "../_lib/use-days";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import type { SayYes } from "./change-card";
import { Choices } from "./choices";

/**
 * A plan put on another day or time: each that can mean, to pick from. Picking
 * is the yes, since all of it is on the button, so nothing asks twice.
 */
export function MoveCard({
  moving,
  busy,
  onYes,
}: {
  moving: AssistantMove;
  busy: boolean;
  onYes: SayYes;
}) {
  const settings = useWords();
  const { t, numerals } = settings;
  const found = useDays([moving.date, ...moving.days.map((day) => day.date)]);
  const [now, ...days] = found?.days ?? [];
  const isNewTime = moving.days.some(({ time }) => !isSameTime(time, moving.time));
  useSaid(
    found && now
      ? spoken.movePlan(
          moving.title,
          moving.days.flatMap(({ time }, index) => {
            const day = days[index];
            return day
              ? [{ day: saidDay(day, found.todayIso), time: isNewTime ? time : null }]
              : [];
          }),
        )
      : null,
  );
  if (!found || !now) return null;

  const { todayIso } = found;
  const several = moving.days.length > 1;
  const title = isNewTime
    ? t(several ? "assistant.move-which-time" : "assistant.move-to-this-time")
    : t(several ? "assistant.move-which" : "assistant.move-to-this");

  /** What tells two days apart. A day that was named, or one before the
   * plan's own, needs no more than its date. */
  const counted = (from: CountedFrom, day: Conversion) => {
    const start = { today: todayIso, plan: now.gregorian, named: null }[from];
    const days = start ? daysBetween(start, day.gregorian) : 0;
    if (days <= 0) return null;
    return t(from === "today" ? "assistant.days-from-today" : "assistant.days-from-plan").replace(
      "{n}",
      digits(days, numerals),
    );
  };

  return (
    <fieldset disabled={busy} className="min-w-0">
      <Choices
        changes
        title={title.replace("{title}", moving.title)}
        about={t("assistant.move-now").replace(
          "{when}",
          [dayTitle(now, todayIso, settings), moving.time && timeTitle(moving.time, settings)]
            .filter(Boolean)
            .join(", "),
        )}
        choices={moving.days.flatMap(({ date, time, countedFrom }, index) => {
          const day = days[index];
          if (!day) return [];
          const at = time && timeTitle(time, settings);
          const label = [dayTitle(day, todayIso, settings), isNewTime && at]
            .filter(Boolean)
            .join(", ");
          return {
            id: String(index),
            label,
            note: [counted(countedFrom, day), dayNote(day, todayIso, settings)]
              .filter(Boolean)
              .join(" · "),
            pick: () =>
              onYes(
                { kind: "movePlan", id: moving.id, date, time },
                {
                  title: t("assistant.moved").replace("{day}", label),
                  said: spoken.moved,
                  about: [moving.title, !isNewTime && at].filter(Boolean).join(" · "),
                  undone: t("assistant.moved-back"),
                },
              ),
          };
        })}
      />
    </fieldset>
  );
}

const isSameTime = (one: PlanTime | null, other: PlanTime | null) =>
  one?.hour === other?.hour && one?.minute === other?.minute;

/** When a plan is, to tell two of the same name apart. */
export function PlanWhen({ plan }: { plan: Pick<AssistantMove, "date" | "time"> }) {
  const settings = useWords();
  const found = useDays([plan.date]);
  const day = found?.days[0];
  if (!found || !day) return "…";
  return [dayTitle(day, found.todayIso, settings), plan.time && timeTitle(plan.time, settings)]
    .filter(Boolean)
    .join(" · ");
}

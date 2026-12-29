import { useSettings } from "../../../shared/context/settings-context";
import type { Conversion } from "../../../shared/lib/ipc";
import { digits } from "../../../shared/lib/numerals";
import { daysBetween } from "../../../shared/lib/relative-day";
import type { AssistantMove } from "../../../types/api/AssistantMove";
import type { CountedFrom } from "../../../types/api/CountedFrom";
import { dayNote, dayTitle, saidDay, timeTitle } from "../_lib/day-text";
import { spoken } from "../_lib/spoken";
import { useDays } from "../_lib/use-days";
import { useSaid } from "../_lib/use-voice";
import type { SayYes } from "./change-card";
import { Choices } from "./choices";

/**
 * A plan put on another day: each day that can mean, to pick from. Picking
 * is the yes, since the whole date is on the button, so nothing asks twice.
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
  const settings = useSettings();
  const { t, numerals } = settings;
  const found = useDays([moving.date, ...moving.days.map((day) => day.date)]);
  const [now, ...days] = found?.days ?? [];
  useSaid(
    found && now
      ? spoken.movePlan(
          moving.title,
          days.flatMap((day) => (day ? [saidDay(day, found.todayIso)] : [])),
        )
      : null,
  );
  if (!found || !now) return null;

  const { todayIso } = found;
  const time = moving.time && timeTitle(moving.time, settings);
  const title = t(moving.days.length > 1 ? "assistant.move-which" : "assistant.move-to-this");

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
        title={title.replace("{title}", moving.title)}
        about={t("assistant.move-now").replace(
          "{when}",
          [dayTitle(now, todayIso, settings), time].filter(Boolean).join(", "),
        )}
        choices={moving.days.flatMap(({ date, countedFrom }, index) => {
          const day = days[index];
          if (!day) return [];
          const label = dayTitle(day, todayIso, settings);
          return {
            id: countedFrom,
            label,
            note: [counted(countedFrom, day), dayNote(day, todayIso, settings)]
              .filter(Boolean)
              .join(" · "),
            pick: () =>
              onYes(
                { kind: "movePlan", id: moving.id, date },
                {
                  title: t("assistant.moved").replace("{day}", label),
                  said: spoken.moved,
                  about: [moving.title, time].filter(Boolean).join(" · "),
                  undone: t("assistant.moved-back"),
                },
              ),
          };
        })}
      />
      <p className="assistant__muted mt-3">{t("assistant.move-nothing-yet")}</p>
    </fieldset>
  );
}

/** When a plan is, to tell two of the same name apart. */
export function PlanWhen({ moving }: { moving: AssistantMove }) {
  const settings = useSettings();
  const found = useDays([moving.date]);
  const day = found?.days[0];
  if (!found || !day) return "…";
  return [dayTitle(day, found.todayIso, settings), moving.time && timeTitle(moving.time, settings)]
    .filter(Boolean)
    .join(" · ");
}

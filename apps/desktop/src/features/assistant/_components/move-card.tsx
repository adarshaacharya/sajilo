import { useSettings } from "../../../shared/context/settings-context";
import { digits } from "../../../shared/lib/numerals";
import { daysBetween } from "../../../shared/lib/relative-day";
import type { AssistantMove } from "../../../types/api/AssistantMove";
import { dayNote, dayTitle, timeTitle } from "../_lib/day-text";
import { useDays } from "../_lib/use-days";
import type { SayYes } from "./change-card";
import { Choices } from "./choices";

/**
 * A plan put off by some days: each day that can mean, to pick from. Picking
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
  if (!found || !now) return null;

  const { todayIso } = found;
  const time = moving.time && timeTitle(moving.time, settings);
  const title = t(moving.days.length > 1 ? "assistant.move-which" : "assistant.move-to-this");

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
          const from = countedFrom === "today" ? todayIso : now.gregorian;
          const label = dayTitle(day, todayIso, settings);
          return {
            id: countedFrom,
            label,
            note: `${t(
              countedFrom === "today" ? "assistant.days-from-today" : "assistant.days-from-plan",
            ).replace(
              "{n}",
              digits(daysBetween(from, day.gregorian), numerals),
            )} · ${dayNote(day, todayIso, settings)}`,
            pick: () =>
              onYes(
                { kind: "movePlan", id: moving.id, date },
                {
                  title: t("assistant.moved").replace("{day}", label),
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

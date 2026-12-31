import type { AssistantSaved } from "../../../types/api/AssistantSaved";
import { REPEATS } from "../../calendar/_components/day-plan-section";
import { dayTitle, saidDay, timeTitle } from "../_lib/day-text";
import { spoken } from "../_lib/spoken";
import { useDays } from "../_lib/use-days";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import type { SayYes } from "./change-card";
import { Action, Foot } from "./foot";
import { TITLE } from "./styles";

/**
 * A saved plan that is to be removed or ticked off: its name and day, so that
 * the wrong one is noticed, and what happens to it.
 */
export function SavedCard({
  plan,
  removes,
  busy,
  onYes,
  onCancel,
}: {
  plan: AssistantSaved;
  /** Taken away altogether, rather than ticked off. */
  removes: boolean;
  busy: boolean;
  onYes: SayYes;
  onCancel: () => void;
}) {
  const settings = useWords();
  const { t } = settings;
  const found = useDays([plan.date]);
  const day = found?.days[0];
  const says = removes ? spoken.removePlan : spoken.tickPlan;
  useSaid(found && day ? says(plan.title, saidDay(day, found.todayIso)) : null);

  const repeat =
    plan.recurrence === "none" ? undefined : REPEATS.find((item) => item.id === plan.recurrence);
  const when = [
    found && day ? dayTitle(day, found.todayIso, settings) : "…",
    plan.time && timeTitle(plan.time, settings),
  ]
    .filter(Boolean)
    .join(", ");

  const confirm = () =>
    onYes(
      removes
        ? { kind: "removePlan", id: plan.id }
        : { kind: "tickPlan", id: plan.id, date: plan.date },
      {
        title: t(removes ? "assistant.removed" : "assistant.ticked"),
        said: removes ? spoken.removed : spoken.ticked,
        about: plan.title,
        undone: t(removes ? "assistant.put-back" : "assistant.unticked"),
      },
    );

  return (
    <section aria-live="polite">
      <h1 className="text-text-secondary">
        {t(removes ? "assistant.remove-plan" : "assistant.tick-plan")}
      </h1>
      <p className={TITLE}>{plan.title}</p>
      <p className="text-text-muted">
        {when}
        {repeat && ` · ${t(repeat.labelKey)}`}
      </p>
      {removes && repeat && <p className="text-text-muted">{t("assistant.remove-every")}</p>}
      <Foot>
        <Action
          label={t("assistant.leave-it")}
          shortcut="escape"
          disabled={busy}
          onPress={onCancel}
        />
        <Action
          label={t(removes ? "action.remove" : "assistant.tick")}
          shortcut="save"
          tone="gold"
          disabled={busy || !day}
          onPress={confirm}
        />
      </Foot>
    </section>
  );
}

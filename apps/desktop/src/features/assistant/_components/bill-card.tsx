import type { AssistantDue } from "../../../types/api/AssistantDue";
import { dayTitle, saidDay } from "../_lib/day-text";
import { spoken } from "../_lib/spoken";
import { useDays } from "../_lib/use-days";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import type { SayYes } from "./change-card";
import { Action, Foot } from "./foot";
import { TITLE } from "./styles";

/** A bill to be marked as paid: which one, and when it comes round again. */
export function BillCard({
  bill,
  busy,
  onYes,
  onCancel,
}: {
  bill: AssistantDue;
  busy: boolean;
  onYes: SayYes;
  onCancel: () => void;
}) {
  const words = useWords();
  const { t } = words;
  const dates = [bill.due, bill.next].filter((date) => date !== null);
  const found = useDays(dates);
  const ready = dates.length === 0 || found;
  const due = bill.due ? found?.days[0] : undefined;
  const next = bill.next ? found?.days[1] : undefined;
  useSaid(
    ready ? spoken.payBill(bill.title, due && found ? saidDay(due, found.todayIso) : null) : null,
  );
  const line = (key: "assistant.due-on" | "assistant.due-next", day: typeof due) =>
    day && found && t(key).replace("{day}", dayTitle(day, found.todayIso, words));

  return (
    <section aria-live="polite">
      <h1 className="text-text-secondary">{t("assistant.pay-bill")}</h1>
      <p className={TITLE}>{bill.title}</p>
      <p className="text-text-muted">
        {[line("assistant.due-on", due), line("assistant.due-next", next)]
          .filter(Boolean)
          .join(" · ")}
      </p>
      <Foot>
        <Action
          label={t("assistant.leave-it")}
          shortcut="escape"
          disabled={busy}
          onPress={onCancel}
        />
        <Action
          label={t("assistant.pay")}
          shortcut="save"
          tone="gold"
          disabled={busy || !ready}
          onPress={() =>
            onYes(
              { kind: "payBill", id: bill.id },
              {
                title: t("assistant.paid"),
                said: spoken.paid,
                about: bill.title,
                undone: t("assistant.unpaid"),
              },
            )
          }
        />
      </Foot>
    </section>
  );
}

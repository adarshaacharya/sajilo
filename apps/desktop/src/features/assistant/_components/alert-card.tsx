import { api } from "../../../shared/lib/ipc";
import { inDigits } from "../../../shared/lib/numerals";
import * as stopwatch from "../../../shared/lib/stopwatch";
import type { AssistantAlert } from "../../../types/api/AssistantAlert";
import { money } from "../../bazar/_lib/format";
import { alertAbout, alertText } from "../_lib/alert-text";
import { spoken } from "../_lib/spoken";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import type { SayYes } from "./change-card";
import { Action, Foot } from "./foot";
import { TITLE } from "./styles";

interface Answers {
  busy: boolean;
  onYes: SayYes;
  onCancel: () => void;
}

/** A price to be told of, with today's beside it: what a wrong digit is seen
 * by. */
export function AlertCard({
  alert,
  check,
  busy,
  onYes,
  onCancel,
}: { alert: AssistantAlert; check: boolean } & Answers) {
  const words = useWords();
  const { t } = words;
  const { price, now, direction } = alert;
  const below = direction === "below";
  useSaid(spoken.priceAlert(price, below));

  const about = alertAbout(alert, words);
  const reached = now !== null && (below ? now <= price : now >= price);
  const away = now === null ? 0 : Math.abs(price / now - 1) * 100;
  const today =
    now === null
      ? null
      : reached
        ? t(below ? "alerts.already-below" : "alerts.already-above")
            .replace("{name}", about)
            .replace("{price}", money.format(price))
        : t(below ? "alerts.now-falls" : "alerts.now-rises")
            .replace("{price}", money.format(now))
            .replace("{away}", away.toFixed(1));

  return (
    <section aria-live="polite">
      <h1 className="text-text-secondary">
        {t("assistant.new-alert")} · {about}
      </h1>
      <p className={TITLE}>{alertText(alert, words)}</p>
      {check && (
        <p className="text-text-muted">
          <span className="font-semibold text-accent-mark">{t("assistant.check")}</span>{" "}
          {t("assistant.compare-price")}
        </p>
      )}
      {today && <p className="text-text-muted">{today}</p>}
      <Foot>
        <Action
          label={t("assistant.dont-save")}
          shortcut="escape"
          disabled={busy}
          onPress={onCancel}
        />
        <Action
          label={t("alerts.save")}
          shortcut="save"
          tone="gold"
          disabled={busy}
          onPress={() => {
            void api.requestNotificationPermission().catch(() => {});
            onYes(
              { kind: "setPriceAlert", alert },
              {
                title: t("assistant.alert-set"),
                said: spoken.alertSet,
                about: `${about} · ${alertText(alert, words)}`,
                undone: t("assistant.alert-gone"),
              },
            );
          }}
        />
      </Foot>
    </section>
  );
}

/** The stopwatch back to nothing, with what would be lost. */
export function ResetCard({ busy, onYes, onCancel }: Answers) {
  const { t, numerals } = useWords();
  const watch = stopwatch.useStopwatch();
  const { minutes, seconds, hours } = stopwatch.parts(stopwatch.useElapsed(watch, 5));
  const two = (value: number) => String(value).padStart(2, "0");
  const time = inDigits(
    [hours > 0 && String(hours), two(minutes), two(seconds)].filter(Boolean).join(":"),
    numerals,
  );
  useSaid(spoken.resetWatch);
  return (
    <section aria-live="polite">
      <h1 className="text-text-secondary">{t("assistant.reset-watch")}</h1>
      <p className={TITLE}>{time}</p>
      <p className="text-text-muted">{t("assistant.reset-watch-hint")}</p>
      <Foot>
        <Action
          label={t("assistant.leave-it")}
          shortcut="escape"
          disabled={busy}
          onPress={onCancel}
        />
        <Action
          label={t("stopwatch.reset")}
          shortcut="save"
          tone="gold"
          disabled={busy}
          onPress={() =>
            onYes(
              { kind: "resetStopwatch" },
              {
                title: t("assistant.was-reset"),
                said: spoken.done,
                about: time,
                undone: t("assistant.changed-back"),
              },
            )
          }
        />
      </Foot>
    </section>
  );
}

import useSWR from "swr";
import { api } from "../../../shared/lib/ipc";
import { inDigits } from "../../../shared/lib/numerals";
import { nothing } from "../_lib/found";
import { spoken } from "../_lib/spoken";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { AnswerCard, Nothing } from "./answers";
import type { SayYes } from "./change-card";
import { Checking } from "./checking";
import { Action, Foot } from "./foot";
import { TITLE } from "./styles";

const litres = (ml: number) => String(ml / 1000);

/** How much was drunk today, of how much. */
export function WaterAnswer() {
  const { t, numerals } = useWords();
  const { data, error } = useSWR("assistant-water", () => api.focusSnapshot(), {
    dedupingInterval: 0,
  });
  const drunk = data?.today.waterMl;
  useSaid(
    error ? spoken.failed : drunk === undefined ? null : spoken.waterToday(drunk),
    drunk === undefined ? nothing("not known") : { water: `${litres(drunk)} litres` },
  );
  const about = t("assistant.water-today");
  if (error) return <Nothing about={about} text={t("assistant.failed")} />;
  if (!data || drunk === undefined)
    return <Checking about={about} doing={t("assistant.doing-look")} />;
  return (
    <AnswerCard
      about={about}
      answer={inDigits(t("assistant.litres").replace("{n}", litres(drunk)), numerals)}
      note={inDigits(
        t("assistant.water-goal").replace("{n}", litres(data.settings.waterGoalMl)),
        numerals,
      )}
    />
  );
}

/** Water drunk just now, or a glass to be taken back. */
export function WaterCard({
  glasses,
  ml,
  busy,
  onYes,
  onCancel,
}: {
  glasses: number;
  ml: number;
  busy: boolean;
  onYes: SayYes;
  onCancel: () => void;
}) {
  const { t, numerals } = useWords();
  const back = glasses < 0;
  const many = Math.abs(glasses);
  const title = inDigits(
    t(many === 1 ? "assistant.glass" : "assistant.glasses").replace("{n}", String(many)),
    numerals,
  );
  useSaid(spoken.logWater(many, back));
  return (
    <section aria-live="polite">
      <h1 className="text-text-secondary">
        {t(back ? "assistant.water-back" : "assistant.log-water")}
      </h1>
      <p className={TITLE}>{title}</p>
      <p className="text-text-muted">
        {inDigits(t("assistant.ml").replace("{n}", String(ml)), numerals)}
      </p>
      <Foot>
        <Action
          label={t("assistant.dont-save")}
          shortcut="escape"
          disabled={busy}
          onPress={onCancel}
        />
        <Action
          label={t(back ? "action.remove" : "assistant.save")}
          shortcut="save"
          tone="gold"
          disabled={busy}
          onPress={() =>
            onYes(
              { kind: "logWater", glasses },
              {
                title: t(back ? "assistant.removed" : "assistant.water-logged"),
                said: back ? spoken.removed : spoken.saved,
                about: title,
                undone: t(back ? "assistant.water-kept" : "assistant.water-unlogged"),
              },
            )
          }
        />
      </Foot>
    </section>
  );
}

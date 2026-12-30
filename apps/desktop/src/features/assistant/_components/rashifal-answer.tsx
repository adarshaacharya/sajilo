import useSWR from "swr";
import { api } from "../../../shared/lib/ipc";
import { catchAsFailed, loadedValue } from "../../../shared/lib/load-state";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import type { RashiSign } from "../../../types/api/RashiSign";
import { isReadingFromToday } from "../../rashifal/_lib/format";
import { MY_SIGN, SIGNS, validSign } from "../../rashifal/_lib/signs";
import { NOT_REACHED, nothing } from "../_lib/found";
import { momentText } from "../_lib/moment-text";
import { spoken } from "../_lib/spoken";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { Nothing } from "./answers";
import { Checking } from "./checking";
import { Copy } from "./copy";

type Asked = Extract<AssistantLook, { kind: "rashifal" }>;

/** The reading of the sign asked for, or of the person's own. */
export function RashifalAnswer({ look }: { look: Asked }) {
  const { t } = useWords();
  const { data: saved, isLoading } = useSWR(look.sign ? null : "my-sign", () =>
    api.getSetting<string>(MY_SIGN).catch(() => null),
  );
  const sign = look.sign ?? validSign(saved ?? null);
  if (!sign && isLoading)
    return <Checking about={t("tab.rashifal")} doing={t("assistant.doing-rashifal")} />;
  return sign ? <Reading sign={sign} period={look.period} /> : <NoSign />;
}

function NoSign() {
  const { t } = useWords();
  useSaid(spoken.noSign, nothing("no sign is set"));
  return <Nothing about={t("tab.rashifal")} text={t("assistant.no-sign")} />;
}

function Reading({ sign, period }: { sign: RashiSign; period: Asked["period"] }) {
  const words = useWords();
  const { t, language } = words;
  const { data: state, isValidating } = useSWR(`rashifal:${period}`, () =>
    catchAsFailed(api.getRashifalPeriod(period)),
  );
  const latest = loadedValue(state);
  const reading = latest?.readings.find((each) => each.sign === sign);
  const named = SIGNS.find((each) => each.id === sign);
  const about = `${named?.[language] ?? sign} · ${t(`rashifal.period-${period}`)}`;
  // Yesterday's reading is never passed off as today's.
  const old =
    latest &&
    (state?.status === "stale" || (period === "daily" && !isReadingFromToday(latest.freshness)));
  const from =
    latest && momentText(latest.freshness.sourceTimestamp ?? latest.freshness.fetchedAt, words);
  useSaid(
    isValidating || !state
      ? null
      : reading && named
        ? `${old && from ? `${spoken.lastKnown(from.said)} ` : ""}${spoken.rashifal(named.ne, old ? null : period, reading.prediction)}`
        : spoken.notReached,
    reading ? { sign, reading: reading.prediction } : NOT_REACHED,
  );
  if (!state) return <Checking about={about} doing={t("assistant.doing-rashifal")} />;
  if (!reading) return <Nothing about={about} text={t("assistant.not-reached")} />;
  return (
    <section aria-live="polite">
      <div className="flex min-w-0 items-center gap-2">
        <p className="text-text-secondary">{about}</p>
        <Copy text={`${about}\n${reading.prediction}`} />
      </div>
      <p className="mt-1 text-[14px] leading-6">{reading.prediction}</p>
      {old && from && (
        <p className="text-text-muted">{t("assistant.last-known").replace("{time}", from.shown)}</p>
      )}
    </section>
  );
}

import { useEffect, useState } from "react";
import useSWR from "swr";
import { api } from "../../../shared/lib/ipc";
import { catchAsFailed, loadedValue } from "../../../shared/lib/load-state";
import { useMotionEnabled } from "../../../shared/lib/motion";
import { inDigits } from "../../../shared/lib/numerals";
import type { IndexPoint } from "../../../types/api/IndexPoint";
import { money2 } from "../../bazar/_lib/format";
import { NOT_REACHED } from "../_lib/found";
import { momentText, saidOn } from "../_lib/moment-text";
import { spoken } from "../_lib/spoken";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { AnswerCard, Nothing } from "./answers";
import { Checking } from "./checking";
import { CHANGE } from "./styles";

const COUNTS_MS = 420;

/** NEPSE now, or at the end of the last session, and always when that was. */
export function NepseAnswer() {
  const words = useWords();
  const { t, numerals } = words;
  const { data, isValidating } = useSWR("bazar-stocks", () => catchAsFailed(api.getStocks(false)));
  const { data: session } = useSWR("bazar-nepse-intraday", () =>
    catchAsFailed(api.getNepseIntraday(false)),
  );
  const market = loadedValue(data);
  const index = market?.nepse ?? null;
  const open = market?.marketStatus?.isOpen ?? false;
  // What is on the computer from before is shown at once, and said only when
  // there is nothing newer.
  const old = data?.status === "stale" || (isValidating && Boolean(index));
  const at = market
    ? ((open ? null : market.marketStatus?.asOf) ??
      market.freshness.sourceTimestamp ??
      market.freshness.fetchedAt)
    : null;
  const shown = useCounting(index ? index.value - index.change : 0, index?.value ?? 0);
  useSaid(
    isValidating || !data
      ? null
      : index && at
        ? spoken.nepse(
            index.value,
            index.change,
            open && !old
              ? { is: "open" }
              : !open && market?.marketStatus?.asOf
                ? { is: "closed", on: saidOn(at) }
                : { is: "seen", at: momentText(at, words).said },
          )
        : spoken.notReached,
    index
      ? {
          index: money2.format(index.value),
          change: `${index.change < 0 ? "-" : "+"}${money2.format(Math.abs(index.change))}`,
          market: open ? "open" : "closed",
        }
      : NOT_REACHED,
  );

  if (!data) return <Checking about="NEPSE" doing={t("assistant.doing-nepse")} />;
  if (!index || !at) return <Nothing about="NEPSE" text={t("assistant.not-reached")} />;
  const up = index.change >= 0;
  const flat = Math.abs(index.change) < 0.005;
  const change = `${money2.format(Math.abs(index.change))} (${money2.format(Math.abs(index.changePercent))}%)`;
  return (
    <AnswerCard
      about={`NEPSE · ${t(open ? "assistant.market-open" : "assistant.market-closed")}`}
      answer={
        <>
          {inDigits(money2.format(shown), numerals)}
          <span className={`${CHANGE} ${flat ? "" : up ? "text-positive" : "text-negative"}`}>
            {!flat && (up ? "▲ " : "▼ ")}
            {inDigits(change, numerals)}
          </span>
        </>
      }
      copy={inDigits(money2.format(index.value), numerals)}
      aside={<Spark points={loadedValue(session)?.points ?? []} up={up} />}
      note={t(old ? "assistant.last-known" : "assistant.as-of").replace(
        "{time}",
        momentText(at, words).shown,
      )}
    />
  );
}

/** Counts from the last close to the number, so the eye sees which way it
 * went. */
function useCounting(from: number, to: number): number {
  const moves = useMotionEnabled();
  const [part, setPart] = useState(0);
  useEffect(() => {
    if (to === 0) return;
    const since = performance.now();
    let frame = 0;
    const step = () => {
      const now = moves ? Math.min(1, (performance.now() - since) / COUNTS_MS) : 1;
      setPart(1 - (1 - now) ** 3);
      if (now < 1) frame = requestAnimationFrame(step);
    };
    step();
    return () => cancelAnimationFrame(frame);
  }, [to, moves]);
  return part === 1 ? to : from + (to - from) * part;
}

const WIDE = 112;
const HIGH = 40;

/** The session as one line: its shape, without numbers. */
function Spark({ points, up }: { points: IndexPoint[]; up: boolean }) {
  if (points.length < 2) return null;
  const values = points.map((point) => point.value);
  const least = Math.min(...values);
  const range = Math.max(...values) - least || 1;
  const line = values
    .map((value, at) => {
      const x = 2 + (at / (values.length - 1)) * (WIDE - 4);
      const y = HIGH - 3 - ((value - least) / range) * (HIGH - 6);
      return `${at === 0 ? "M" : "L"}${x.toFixed(1)} ${y.toFixed(1)}`;
    })
    .join("");
  return (
    <svg
      viewBox={`0 0 ${WIDE} ${HIGH}`}
      className={`mb-1.5 h-10 w-28 shrink-0 in-data-example:w-18 ${up ? "text-positive" : "text-negative"}`}
      fill="none"
      stroke="currentColor"
      strokeWidth={2}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden="true"
    >
      <path
        d={line}
        pathLength={1}
        strokeDasharray={1}
        className="animate-[assistant-draw_700ms_ease-out_120ms_both]"
      />
    </svg>
  );
}

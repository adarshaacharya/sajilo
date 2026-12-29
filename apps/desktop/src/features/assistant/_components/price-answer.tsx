import type { ReactNode } from "react";
import useSWR from "swr";
import { api } from "../../../shared/lib/ipc";
import { catchAsFailed, loadedValue } from "../../../shared/lib/load-state";
import { inDigits } from "../../../shared/lib/numerals";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import type { LoadState } from "../../../types/api/LoadState";
import type { StockQuote } from "../../../types/api/StockQuote";
import {
  fuelName,
  fuelNepaliName,
  metalName,
  metalNepaliName,
  metalWorth,
  money,
  money2,
} from "../../bazar/_lib/format";
import { amountForNpr, nprForAmount } from "../../forex/_lib/format";
import { momentText } from "../_lib/moment-text";
import { spoken } from "../_lib/spoken";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { AnswerCard, Nothing } from "./answers";

type Of<Kind extends AssistantLook["kind"]> = Extract<AssistantLook, { kind: Kind }>;

/** One price, from wherever it was read. */
interface Price {
  answer: string;
  /** Since the price before it. Left out where that isn't what was asked. */
  change?: number;
  /** When it was true, as its source says. */
  at: string;
  /** A line on how it was worked out. */
  note?: string;
  said: string;
}

/**
 * A price, with the day or hour it is from. An old one is shown while a newer
 * is looked for, and said only when there is none.
 */
function PriceCard({
  about,
  state,
  checking,
  price,
  since,
}: {
  about: string;
  state: LoadState<unknown> | undefined;
  checking: boolean;
  /** Null when its source has no such price. */
  price: Price | null;
  /** For a price that holds until it is changed: the day it was set. */
  since?: boolean;
}) {
  const words = useWords();
  const { t, numerals } = words;
  const reached = loadedValue(state) !== undefined;
  const old = state?.status === "stale";
  const when = price && momentText(price.at, words);
  useSaid(
    checking || !state
      ? null
      : !reached
        ? spoken.notReached
        : price && when
          ? `${old ? `${spoken.lastKnown(when.said)} ` : ""}${price.said}`
          : spoken.noPrice,
  );

  if (!state) return <AnswerCard about={about} answer="…" />;
  if (!reached) return <Nothing about={about} text={t("assistant.not-reached")} />;
  if (!price || !when) return <Nothing about={about} text={t("assistant.no-price")} />;
  const line = t(old ? "assistant.last-known" : since ? "assistant.since" : "assistant.as-of");
  return (
    <AnswerCard
      about={about}
      answer={
        <>
          {inDigits(price.answer, numerals)}
          {price.change !== undefined && <Change by={price.change} />}
        </>
      }
      note={[price.note && inDigits(price.note, numerals), line.replace("{time}", when.shown)]
        .filter(Boolean)
        .join(" · ")}
    />
  );
}

function Change({ by }: { by: number }): ReactNode {
  const { numerals } = useWords();
  if (Math.abs(by) < 0.005) return null;
  return (
    <span className={`assistant__change ${by > 0 ? "text-positive" : "text-negative"}`}>
      {by > 0 ? "▲ " : "▼ "}
      {inDigits(money.format(Math.abs(by)), numerals)}
    </span>
  );
}

const useBazar = () => useSWR("assistant-bazar", () => api.getBazar(false));

export function MetalAnswer({ look: { metal, amount, unit } }: { look: Of<"metal"> }) {
  const { t, language, numerals } = useWords();
  const { data, error, isValidating } = useBazar();
  const state = data?.metals ?? failed(error);
  const market = loadedValue(state);
  const worth = market ? metalWorth(market, metal, amount, unit) : null;
  const rate = market?.rates.find((each) => each.metal === metal && each.unit === unit);
  const one = amount === 1 && rate;
  const much = `${inDigits(money.format(amount), numerals)} ${t(`assistant.${unit}`)}`;
  return (
    <PriceCard
      about={`${language === "ne" ? metalNepaliName(metal) : metalName(metal)} · ${much}`}
      state={state}
      checking={isValidating}
      price={
        market && worth !== null
          ? {
              answer: `Rs ${money.format(worth)}`,
              change: one ? one.price - one.previousPrice : undefined,
              at: market.freshness.sourceTimestamp ?? market.freshness.fetchedAt,
              said: spoken.metal(metalNepaliName(metal), amount, unit, worth),
            }
          : null
      }
    />
  );
}

export function FuelAnswer({ look: { fuel } }: { look: Of<"fuel"> }) {
  const { t, language } = useWords();
  const { data, error, isValidating } = useBazar();
  const state = data?.fuel ?? failed(error);
  const market = loadedValue(state);
  const price = market?.prices.find((each) => each.fuel === fuel);
  const name = language === "ne" ? fuelNepaliName(fuel) : fuelName(fuel);
  const each = fuel === "lpg" ? "assistant.a-cylinder" : "assistant.a-litre";
  return (
    <PriceCard
      about={`${name} · ${t(each)}`}
      state={state}
      checking={isValidating}
      since
      price={
        market && price
          ? {
              answer: `Rs ${money.format(price.price)}`,
              change: price.price - price.previousPrice,
              at: nepaliDay(price.changedOn ?? market.effectiveFrom),
              said: spoken.fuel(fuelNepaliName(fuel), fuel === "lpg", price.price),
            }
          : null
      }
    />
  );
}

export function ForexAnswer({ look: { currency, amount, from_npr } }: { look: Of<"forex"> }) {
  const { data: state, isValidating } = useSWR("assistant-forex", () =>
    catchAsFailed(api.getForex(false)),
  );
  const market = loadedValue(state);
  const rate = market?.rates.find((each) => each.currencyCode === currency);
  const asked = from_npr ? `Rs ${money.format(amount)}` : `${money.format(amount)} ${currency}`;
  const worth = rate && (from_npr ? amountForNpr(rate, amount) : nprForAmount(rate, amount));
  const { numerals } = useWords();
  return (
    <PriceCard
      about={inDigits(asked, numerals)}
      state={state}
      checking={isValidating}
      price={
        market && rate && worth !== undefined
          ? {
              answer: from_npr
                ? `${money2.format(worth)} ${currency}`
                : `Rs ${money2.format(worth)}`,
              note: `${rate.unit} ${currency} = Rs ${money2.format(from_npr ? rate.sell : rate.buy)}`,
              at: nepaliDay(market.date),
              said: spoken.forex(currency, amount, from_npr, worth),
            }
          : null
      }
    />
  );
}

export function ShareAnswer({ look: { company } }: { look: Of<"share"> }) {
  // The key Bazar keeps it under, so the two never show different numbers.
  const { data: state, isValidating } = useSWR("bazar-stocks", () =>
    catchAsFailed(api.getStocks(false)),
  );
  const market = loadedValue(state);
  const quote = market && quoteOf(market.quotes, company);
  const open = market?.marketStatus?.isOpen ?? false;
  return (
    <PriceCard
      about={quote ? [quote.symbol, quote.companyName].filter(Boolean).join(" · ") : company}
      state={state}
      checking={isValidating}
      price={
        market && quote
          ? {
              answer: `Rs ${money2.format(quote.ltp)}`,
              change: quote.change,
              at:
                (open ? null : market.marketStatus?.asOf) ??
                market.freshness.sourceTimestamp ??
                market.freshness.fetchedAt,
              said: spoken.share(quote.ltp, quote.change),
            }
          : null
      }
    />
  );
}

/** By its symbol, else by its name when only one company has those words in
 * it: never a guess between two. */
function quoteOf(quotes: StockQuote[], company: string): StockQuote | undefined {
  const asked = company.trim().toUpperCase();
  const exact = quotes.find((quote) => quote.symbol.toUpperCase() === asked);
  if (exact) return exact;
  const named = quotes.filter((quote) => quote.companyName?.toUpperCase().includes(asked));
  return named.length === 1 ? named[0] : undefined;
}

const failed = (error: unknown): LoadState<never> | undefined =>
  error ? { status: "failed", value: String(error) } : undefined;

/** A day a source gives without a time, as that day in Nepal. */
const nepaliDay = (date: string) => (date.length === 10 ? `${date}T12:00:00+05:45` : date);

import useSWR from "swr";
import { useDirectory } from "../../../shared/lib/directory";
import { api } from "../../../shared/lib/ipc";
import { catchAsFailed } from "../../../shared/lib/load-state";
import { useNepalDay } from "../../../shared/lib/nepal-day";
import { digits, inDigits } from "../../../shared/lib/numerals";
import { money2 } from "../../bazar/_lib/format";
import { findContact } from "./find-contact";
import { useWords } from "./use-words";

/** A request, and what comes of it right now; null when that isn't known. */
export interface Example {
  id: "day" | "nepse" | "police";
  asks: string;
  gets: string | null;
}

/** Requests with their real answers, to show what this is for. */
export function useExamples(): Example[] {
  const { t, language, numerals, dates } = useWords();
  const day = useNepalDay();
  const { data: today } = useSWR(["assistant-example-day", day], () => api.today());
  const { data: market } = useSWR("bazar-stocks", () => catchAsFailed(api.getStocks(false)));
  const directory = useDirectory();
  const police = findContact(directory, { name: "police", said: null, website: false });
  const nepali = language === "ne" || dates === "devanagari";
  // An old number would need its date beside it.
  const nepse = market?.status === "fresh" ? market.value.nepse : null;
  const number = police.closest ? undefined : police.contacts[0]?.number;
  return [
    {
      id: "day",
      asks: t("assistant.example-spoken"),
      gets: today
        ? `${digits(today.nepali.day, dates)} ${nepali ? today.nepaliMonthName : today.englishMonthName}`
        : null,
    },
    {
      id: "nepse",
      asks: t("assistant.ask-nepse"),
      gets: nepse ? inDigits(money2.format(nepse.value), numerals) : null,
    },
    {
      id: "police",
      asks: t("assistant.example-police"),
      gets: number ? inDigits(number, numerals) : null,
    },
  ];
}

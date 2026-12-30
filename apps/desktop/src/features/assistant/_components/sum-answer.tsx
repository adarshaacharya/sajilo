import { inDigits } from "../../../shared/lib/numerals";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import { money } from "../../bazar/_lib/format";
import { spoken } from "../_lib/spoken";
import { UNITS } from "../_lib/units";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { AnswerCard } from "./answers";

type Of<Kind extends AssistantLook["kind"]> = Extract<AssistantLook, { kind: Kind }>;

const small = new Intl.NumberFormat("en-IN", { maximumSignificantDigits: 3 });

/** Two decimals, but never so few that a small amount becomes nothing. */
const number = (value: number) => (value < 1 ? small : money).format(value);

/** So much land or weight in another unit. */
export function ConversionAnswer({ look }: { look: Of<"land"> | Of<"weight"> }) {
  const { language, numerals } = useWords();
  const { value, from, to, worth } = look;
  useSaid(spoken.conversion(value, UNITS[from].ne, worth, UNITS[to].ne), {
    result: `${number(worth)} ${UNITS[to].en}`,
  });
  const written = (much: number, unit: typeof from) =>
    inDigits(`${number(much)} ${UNITS[unit][language]}`, numerals);
  return <AnswerCard about={written(value, from)} answer={written(worth, to)} />;
}

export function VatAnswer({ look: { added, base, vat, total } }: { look: Of<"vat"> }) {
  const { t, numerals } = useWords();
  const rupees = (much: number) => inDigits(`Rs ${money.format(much)}`, numerals);
  useSaid(spoken.vat(added, added ? total : base, vat), {
    before_vat: `Rs ${money.format(base)}`,
    vat: `Rs ${money.format(vat)}`,
    total: `Rs ${money.format(total)}`,
  });
  return (
    <AnswerCard
      about={t(added ? "assistant.vat-added" : "assistant.vat-removed").replace(
        "{amount}",
        rupees(added ? base : total),
      )}
      answer={rupees(added ? total : base)}
      note={`${t("tools.vat-amount")} ${rupees(vat)}`}
    />
  );
}

export function InterestAnswer({ look }: { look: Of<"interest"> }) {
  const { t, numerals } = useWords();
  const { principal, rate, years, interest, total } = look;
  const rupees = (much: number) => `Rs ${money.format(much)}`;
  const terms = t(years === 1 ? "assistant.interest-year" : "assistant.interest-years")
    .replace("{rate}", number(rate))
    .replace("{years}", number(years));
  useSaid(spoken.interest(interest, total), {
    interest: rupees(interest),
    total: rupees(total),
  });
  return (
    <AnswerCard
      about={inDigits(`${t("tools.interest-amount")} · ${rupees(principal)} · ${terms}`, numerals)}
      answer={inDigits(rupees(interest), numerals)}
      note={inDigits(`${t("tools.total")} ${rupees(total)}`, numerals)}
    />
  );
}

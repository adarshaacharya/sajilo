import type { AssistantAlert } from "../../../types/api/AssistantAlert";
import { metalName, metalNepaliName, money } from "../../bazar/_lib/format";
import type { Words } from "./use-words";

/** "NABIL", or "Fine gold, a tola": metals are watched as they are quoted. */
export function alertAbout({ item }: AssistantAlert, { t, language }: Words): string {
  if (item.kind === "stock") return item.symbol;
  const name = language === "ne" ? metalNepaliName(item.metal) : metalName(item.metal);
  return `${name} (${t("assistant.tola")})`;
}

/** "Alert when below Rs 520". */
export function alertText({ direction, price }: AssistantAlert, { t }: Words): string {
  return t(direction === "below" ? "alerts.set-below" : "alerts.set-above").replace(
    "{price}",
    money.format(price),
  );
}

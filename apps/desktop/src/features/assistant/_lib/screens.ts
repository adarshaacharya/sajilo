import { TABS } from "../../../shared/components/tab-bar";
import type { useSettings } from "../../../shared/context/settings-context";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import type { NepaliDate } from "../../../types/api/NepaliDate";

type TFn = ReturnType<typeof useSettings>["t"];

/** Screens with no tab of their own, by route. */
const OTHERS: Record<string, Parameters<TFn>[0]> = {
  "/converter": "screen.date-converter",
  "/day": "screen.date-details",
  "/events": "tab.events",
  "/weather": "screen.weather",
  "/more": "screen.more",
  "/settings": "screen.settings",
  "/settings/assistant": "assistant.name",
  "/settings/notifications": "screen.notifications",
};

/** What a screen is called, from its route; anything after `?` picks a part
 * of it and doesn't change the name. */
export function screenName(route: string, t: TFn): string {
  const path = route.split("?")[0] ?? route;
  return t(OTHERS[path] ?? TABS.find((tab) => tab.to === path)?.labelKey ?? "tab.today");
}

/** The page that has what an answer is about, and more of it. */
export function pageOf(look: AssistantLook): string {
  switch (look.kind) {
    case "worldTime":
      return "/tools?tab=clock";
    case "day":
      return dayRoute(look.date);
    case "festival":
    case "nextHoliday":
      return "/events";
    case "bill":
      return "/bills";
    case "nepse":
    case "share":
      return "/bazar?tab=stocks&view=nepse&section=market";
    case "metal":
      return "/bazar?tab=metals";
    case "fuel":
      return "/bazar?tab=fuel";
    case "forex":
      return "/bazar?tab=forex";
    case "weather":
      return "/weather";
    case "rashifal":
      return "/rashifal";
    case "plans":
      return look.date ? dayRoute(look.date) : "/events";
    case "contact":
      return "/directory";
    case "numbers":
      return "/keeper";
    case "water":
      return "/focus";
    case "news":
      return "/news";
    case "land":
    case "weight":
    case "vat":
    case "interest":
      return `/tools?tab=${look.kind}`;
    case "already":
      return look.page;
    case "openScreen":
      return look.route;
  }
}

const dayRoute = ({ year, month, day }: NepaliDate) => `/day?y=${year}&m=${month}&d=${day}`;

/** Whether the window answers it itself; the rest is only on its page. */
export function isAnswered(look: AssistantLook): boolean {
  return look.kind !== "openScreen";
}

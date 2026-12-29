import { TABS } from "../../../shared/components/tab-bar";
import type { useSettings } from "../../../shared/context/settings-context";

type TFn = ReturnType<typeof useSettings>["t"];

/** Screens with no tab of their own, by route. */
const OTHERS: Record<string, Parameters<TFn>[0]> = {
  "/converter": "screen.date-converter",
  "/day": "screen.date-details",
  "/events": "tab.events",
  "/weather": "screen.weather",
  "/more": "screen.more",
  "/settings": "screen.settings",
  "/settings/assistant": "assistant.ask",
  "/settings/notifications": "screen.notifications",
};

/** What a screen is called, from its route; anything after `?` picks a part
 * of it and doesn't change the name. */
export function screenName(route: string, t: TFn): string {
  const path = route.split("?")[0] ?? route;
  return t(OTHERS[path] ?? TABS.find((tab) => tab.to === path)?.labelKey ?? "tab.today");
}

import { expect, test } from "bun:test";
import shared from "../../../fixtures/tabs.json";
import { TABS } from "../src/shared/components/tab-bar";
import {
  DEFAULT_MODULES,
  type ModulePrefs,
  withoutOldDefault,
} from "../src/shared/context/settings-context";
import { placeTab, type TabGroup, tabGroups } from "../src/shared/lib/tab-arrange";

// The shell moves a tab when it is asked to, by `sajilo_core::tabs`; both are
// held to the same cases.
test("a tab is moved as the shell moves it", () => {
  expect(TABS.slice(1).map((tab) => [tab.to, tab.module as string])).toEqual(shared.tabs);
  expect(DEFAULT_MODULES.tabBar).toEqual(shared.defaultBar);
  for (const { what, tabBar, moreOrder, hidden, moved, gives } of shared.cases) {
    const modules: ModulePrefs = { ...DEFAULT_MODULES, tabBar, moreOrder };
    for (const tab of TABS) {
      if (tab.module) modules[tab.module] = !hidden.includes(tab.to);
    }
    const [to = "", group] = moved;
    const next = placeTab(modules, TABS, to, group as TabGroup);
    expect(next && tabGroups(TABS, next), what).toEqual(gives);
    // Read again the next time Sajilo starts, it is still so.
    if (next) expect(withoutOldDefault(next.tabBar, next.moreOrder), what).toEqual(next.tabBar);
  }
});

test("only an old default bar nobody touched moves with the default", () => {
  const old = ["/bazar", "/news", "/focus", "/rashifal", "/tools"];
  expect(withoutOldDefault(old, [])).toEqual(DEFAULT_MODULES.tabBar);
  expect(withoutOldDefault(old, ["/games"])).toEqual(old);
});

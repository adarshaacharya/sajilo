/**
 * What the app keeps for each setting a request here can change, as
 * `assistant/own.rs` writes them in the app.
 */
import { DEFAULT_MODULES } from "../../../desktop/src/shared/context/settings-context";
import type { AssistantSetting } from "../../../desktop/src/types/api/AssistantSetting";
import type { AssistantSettingName } from "../../../desktop/src/types/api/AssistantSettingName";
import type { AssistantValue } from "../../../desktop/src/types/api/AssistantValue";
import { kept } from "./kept";

/** By the assistant's name for it: what it is kept as, and what it is while
 * nothing was chosen. */
const KEYS: Partial<Record<AssistantSettingName, [key: string, first: string | boolean]>> = {
  theme: ["theme", "system"],
  language: ["language", "en"],
  numerals: ["numeralStyle", "devanagari"],
  textSize: ["textSize", "default"],
  accent: ["accent", "marigold"],
  weatherCard: ["weatherEnabled", true],
  nepseCard: ["nepseCardEnabled", true],
  goldCard: ["goldCardEnabled", true],
  silverCard: ["silverCardEnabled", true],
  forexCard: ["forexEnabled", true],
};

function now(name: AssistantSettingName): AssistantValue | null {
  const [key, first] = KEYS[name] ?? [];
  if (!key) return null;
  const held = kept.settings[key] ?? first;
  return typeof held === "boolean"
    ? { kind: "switch", on: held }
    : { kind: "choice", choice: String(held) };
}

const bar = () => (kept.settings.tabBar as string[] | undefined) ?? DEFAULT_MODULES.tabBar;

/** The same change, from how it is now. */
export function asItIs(setting: AssistantSetting): AssistantSetting {
  if (setting.kind === "set") return { ...setting, from: now(setting.name) ?? setting.from };
  if (setting.kind === "tab") {
    const from = bar().includes(setting.route) ? "bar" : "more";
    const pushed = setting.to === "bar" && from !== "bar" ? (bar().at(-1) ?? null) : null;
    return { ...setting, from, pushed };
  }
  return setting;
}

export const isSo = (setting: AssistantSetting) =>
  setting.kind !== "pin" && JSON.stringify(setting.from) === JSON.stringify(setting.to);

export function writes(setting: AssistantSetting): Record<string, unknown> {
  if (setting.kind === "set") {
    const [key] = KEYS[setting.name] ?? [];
    const { to } = setting;
    if (!key) return {};
    return { [key]: to.kind === "switch" ? to.on : to.kind === "choice" ? to.choice : null };
  }
  if (setting.kind === "tab") {
    const others = bar().filter((route) => route !== setting.route && route !== setting.pushed);
    const under = (kept.settings.moreOrder as string[] | undefined) ?? [];
    const more = under.filter((route) => route !== setting.route);
    return setting.to === "bar"
      ? { tabBar: [...others, setting.route], moreOrder: [setting.pushed, ...more].filter(Boolean) }
      : { tabBar: others, moreOrder: [...more, setting.route] };
  }
  return {};
}

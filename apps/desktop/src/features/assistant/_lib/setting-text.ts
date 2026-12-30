import { TABS } from "../../../shared/components/tab-bar";
import { inDigits } from "../../../shared/lib/numerals";
import type { AssistantList } from "../../../types/api/AssistantList";
import type { AssistantSetting } from "../../../types/api/AssistantSetting";
import type { AssistantSettingName } from "../../../types/api/AssistantSettingName";
import type { AssistantValue } from "../../../types/api/AssistantValue";
import { SIGNS } from "../../rashifal/_lib/signs";
import { timeTitle } from "./day-text";
import type { Words } from "./use-words";

type LabelKey = Parameters<Words["t"]>[0];

/** Every setting by the name its own page has for it. */
const NAMES: Record<AssistantSettingName, LabelKey> = {
  theme: "settings.theme",
  language: "settings.language",
  numerals: "settings.numerals",
  textSize: "settings.text-size",
  accent: "settings.accent",
  clock: "settings.clock",
  homePlace: "settings.city",
  rashi: "rashifal.is-mine",
  workHours: "focus.hours.title",
  quietHours: "notifications.quiet",
  eyeBreak: "focus.kind.eyes",
  standBreak: "focus.kind.move",
  waterBreak: "focus.kind.water",
  waterGoal: "assistant.daily-water",
  breakfast: "focus.kind.breakfast",
  lunch: "focus.kind.lunch",
  dinner: "focus.kind.dinner",
  bedtime: "focus.kind.bedtime",
  notifications: "notifications.all",
  notificationsPause: "assistant.pause-notifications",
  breaksPause: "assistant.pause-breaks",
  holidayReminder: "reminder.holiday-tomorrow",
  festivalReminder: "reminder.festival-tomorrow",
  ipoReminder: "reminder.ipo-closing-day",
  rashifalReminder: "reminder.daily-rashifal",
  quizReminder: "quiz.daily.title",
  weatherCard: "feature.weather",
  nepseCard: "dashboard.nepse",
  goldCard: "metals.chart-gold",
  silverCard: "metals.chart-silver",
  forexCard: "feature.forex",
  clocksCard: "mini.line.clock",
};

const LISTS: Record<AssistantList, LabelKey> = {
  shares: "assistant.nepse",
  stations: "tab.radio",
  vegetables: "bazar.vegetables",
  places: "weather.pinned",
  clocks: "mini.line.clock",
  currencies: "feature.forex",
};

/** Every choice, by the word it is saved as. */
const CHOICES: Record<string, LabelKey> = {
  system: "theme.system",
  light: "theme.light",
  dark: "theme.dark",
  ne: "language.nepali",
  en: "language.english",
  devanagari: "numerals.devanagari",
  latin: "numerals.latin",
  small: "settings.text-size-small",
  default: "settings.text-size-default",
  large: "settings.text-size-large",
  marigold: "accent.marigold",
  himali: "accent.himali",
  chandi: "accent.chandi",
  phewa: "accent.phewa",
  ilam: "accent.ilam",
  makhamali: "accent.makhamali",
  kamal: "accent.kamal",
  dhaka: "accent.dhaka",
  rudraksha: "accent.rudraksha",
  "12h": "settings.clock-12",
  "24h": "settings.clock-24",
  none: "assistant.not-paused",
  paused: "assistant.is-paused",
  halfHour: "focus.pause-half-hour",
  hour: "focus.pause-hour",
  day: "assistant.a-day",
  tomorrow: "notifications.pause.tomorrow",
  restOfDay: "focus.pause-rest-of-day",
  untilResumed: "focus.pause-until-resumed",
};

export interface SettingText {
  /** What it is about, and with `from` what of it changes. */
  about: string;
  /** What it was, where that is short enough to stand beside what it becomes. */
  from?: string;
  /** What it becomes, or what is done. */
  title: string;
  /** What else is good to know: what comes of it, or what it was. */
  note?: string;
  /** Enough of it to know it by once it is done. */
  done: string;
}

/** A change to Sajilo itself, as its card and its answer say it. */
export function settingText(setting: AssistantSetting, words: Words): SettingText {
  const { t } = words;
  switch (setting.kind) {
    case "tab": {
      const { to, pushed } = setting;
      const titles = {
        bar: "assistant.tab-to-bar",
        more: "assistant.tab-to-more",
        hidden: "assistant.tab-hide",
      } as const;
      const title = t(titles[to]).replace("{tab}", tabName(setting.route, words));
      return {
        about: t("settings.tab-bar"),
        title,
        done: title,
        note: pushed
          ? t("assistant.tab-pushed").replace("{tab}", tabName(pushed, words))
          : to === "hidden"
            ? t("assistant.tab-hide-note")
            : undefined,
      };
    }
    case "pin": {
      const title = t(setting.pin ? "assistant.pin" : "assistant.unpin").replace(
        "{name}",
        setting.name,
      );
      return { about: t(LISTS[setting.list]), title, done: title };
    }
    case "set": {
      const { name, from, to } = setting;
      if (name.endsWith("Card") && to.kind === "switch") {
        const title = t(to.on ? "assistant.card-show" : "assistant.card-hide").replace(
          "{card}",
          t(NAMES[name]),
        );
        return { about: t("tab.today"), title, done: title };
      }
      const about = t(NAMES[name]);
      const title = valueText(to, words);
      const was = from ? valueText(from, words) : t("assistant.not-chosen");
      const long = from?.kind === "hours" || to.kind === "hours";
      return {
        about,
        title,
        done: `${about}: ${title}`,
        ...(long ? { note: t("assistant.now-it-is").replace("{value}", was) } : { from: was }),
      };
    }
  }
}

function tabName(route: string, { t }: Pick<Words, "t">): string {
  const tab = TABS.find(({ to }) => to === route);
  return tab ? t(tab.labelKey) : route;
}

function valueText(value: AssistantValue, words: Words): string {
  const { t, language, numerals } = words;
  switch (value.kind) {
    case "switch":
      return t(value.on ? "assistant.on" : "assistant.off");
    case "choice": {
      const label = CHOICES[value.choice];
      return label ? t(label) : value.choice;
    }
    case "hours":
      return t("assistant.from-to")
        .replace("{from}", timeTitle(value.from, words))
        .replace("{to}", timeTitle(value.to, words));
    case "at":
      return timeTitle(value.at, words);
    case "water":
      return inDigits(t("assistant.litres").replace("{n}", String(value.ml / 1000)), numerals);
    case "place":
      return language === "ne" ? value.name_ne : value.name;
    case "sign": {
      const sign = SIGNS.find(({ id }) => id === value.sign);
      return sign ? sign[language === "ne" ? "ne" : "en"] : value.sign;
    }
  }
}

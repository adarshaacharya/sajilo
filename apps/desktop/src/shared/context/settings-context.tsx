import {
  createContext,
  type ReactNode,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";
import type { Language } from "../lib/i18n";
import { DEFAULT_LANGUAGE, setActiveLanguage, translate } from "../lib/i18n";
import { api } from "../lib/ipc";
import type { NumeralStyle } from "../lib/numerals";
import { useSettingsChanged } from "../lib/settings-changed";

export type ThemeMode = "system" | "light" | "dark";

/** The accent presets, each named for something every Nepali knows.
 * Marigold (सयपत्री) is the app's own gilt and the default; blue comes next
 * because it is every OS's default, and Chandi (silver) is for people who
 * want no colour at all. */
export const ACCENTS = [
  "marigold",
  "himali",
  "chandi",
  "phewa",
  "ilam",
  "makhamali",
  "kamal",
  "dhaka",
  "rudraksha",
] as const;
export type Accent = (typeof ACCENTS)[number];
export type TextSize = "small" | "default" | "large";

export interface ModulePrefs {
  weatherEnabled: boolean;
  forexEnabled: boolean;
  newsEnabled: boolean;
  bazarEnabled: boolean;
  rashifalEnabled: boolean;
  radioEnabled: boolean;
  /** The home place (a place id): shown on the home screen and in the tray.
   * Always the first of `weatherPins`; kept on its own for what reads it
   * without knowing about pins — the tray, backups. */
  weatherLocation: string;
  /** Every pinned place, home first. */
  weatherPins: string[];
  forexFavourites: string[];
  /** The NEPSE card on Today. Bazar itself is `bazarEnabled`. */
  nepseCardEnabled: boolean;
  /** Gold's and silver's prices on Today, each on its own. */
  goldCardEnabled: boolean;
  silverCardEnabled: boolean;
  clocksEnabled: boolean;
  /** IANA timezones, in the order they were added — the dashboard preview
   * shows the first few in this order. */
  clocks: string[];
  keeperEnabled: boolean;
  focusEnabled: boolean;
  notesEnabled: boolean;
  toolsEnabled: boolean;
  jobsEnabled: boolean;
  billsEnabled: boolean;
  gamesEnabled: boolean;
  linksEnabled: boolean;
  directoryEnabled: boolean;
  /** The tabs on the tab bar after Today, in order (routes, `/news`). The
   * rest are under More; see `shared/lib/tab-layout`. */
  tabBar: string[];
  /** The order of the tabs under More, as arranged; any not listed follow
   * in their usual order. */
  moreOrder: string[];
}

export const DEFAULT_MODULES: ModulePrefs = {
  weatherEnabled: true,
  forexEnabled: true,
  newsEnabled: true,
  bazarEnabled: true,
  rashifalEnabled: true,
  radioEnabled: true,
  weatherLocation: "kathmandu",
  weatherPins: ["kathmandu"],
  forexFavourites: ["USD", "AUD", "GBP", "EUR", "JPY"],
  nepseCardEnabled: true,
  goldCardEnabled: true,
  silverCardEnabled: true,
  clocksEnabled: false,
  clocks: [],
  keeperEnabled: true,
  focusEnabled: true,
  notesEnabled: true,
  toolsEnabled: true,
  jobsEnabled: true,
  billsEnabled: true,
  gamesEnabled: true,
  linksEnabled: true,
  directoryEnabled: true,
  tabBar: ["/bazar", "/news", "/focus", "/rashifal", "/games"],
  moreOrder: [],
};

/** Keeps the home place and the pin list agreeing: the home place is the first
 * pin, and there is always at least one. */
function withHomePlace(modules: ModulePrefs): ModulePrefs {
  const pins = modules.weatherPins.length > 0 ? modules.weatherPins : [modules.weatherLocation];
  return { ...modules, weatherPins: pins, weatherLocation: pins[0] ?? "kathmandu" };
}

const FOREX_OPTIONS = ["USD", "AUD", "GBP", "EUR", "JPY", "INR", "CNY", "SAR", "QAR", "SGD"];

interface Settings {
  language: Language;
  numerals: NumeralStyle;
  theme: ThemeMode;
  accent: Accent;
  textSize: TextSize;
  /** Clocks read 24-hour (`15:05`) rather than 12-hour (`3:05 PM`). */
  clock24: boolean;
  modules: ModulePrefs;
  setLanguage: (value: Language) => void;
  setNumerals: (value: NumeralStyle) => void;
  setTheme: (value: ThemeMode) => void;
  setAccent: (value: Accent) => void;
  setTextSize: (value: TextSize) => void;
  setClock24: (value: boolean) => void;
  setModules: (value: ModulePrefs | ((current: ModulePrefs) => ModulePrefs)) => void;
  t: (key: Parameters<typeof translate>[0]) => string;
}

const SettingsContext = createContext<Settings | null>(null);

/** Earlier default bars: Notes last until 0.1.36, then Tools until 0.1.39. */
const OLD_DEFAULT_TAB_BARS = [
  ["/bazar", "/news", "/focus", "/rashifal", "/notes"],
  ["/bazar", "/news", "/focus", "/rashifal", "/tools"],
];

/**
 * A saved bar identical to the old default was never really chosen, so it
 * moves with the default; any bar someone arranged themselves is kept. Whoever
 * moved a tab has an order of More too, which says so where the bar they came
 * to happens to be an old one: Tools put in the place of Games.
 */
export function withoutOldDefault(tabBar: string[], moreOrder: readonly string[]): string[] {
  const untouched =
    moreOrder.length === 0 &&
    OLD_DEFAULT_TAB_BARS.some(
      (old) => tabBar.length === old.length && tabBar.every((to, index) => to === old[index]),
    );
  return untouched ? DEFAULT_MODULES.tabBar : tabBar;
}

function applyTheme(theme: ThemeMode) {
  if (theme === "system") delete document.documentElement.dataset.theme;
  else document.documentElement.dataset.theme = theme;
}

function applyAccent(accent: Accent) {
  if (accent === "marigold") delete document.documentElement.dataset.accent;
  else document.documentElement.dataset.accent = accent;
}

function applyTextSize(textSize: TextSize) {
  if (textSize === "default") delete document.documentElement.dataset.textSize;
  else document.documentElement.dataset.textSize = textSize;
}

/**
 * Injected once at the popover root rather than threaded through every screen,
 * since almost every surface renders a date.
 */
export function SettingsProvider({ children }: { children: ReactNode }) {
  const [language, setLanguage] = useState<Language>(DEFAULT_LANGUAGE);
  const [numerals, setNumerals] = useState<NumeralStyle>("devanagari");
  const [theme, setThemeState] = useState<ThemeMode>("system");
  const [accent, setAccentState] = useState<Accent>("marigold");
  const [textSize, setTextSizeState] = useState<TextSize>("default");
  const [clock24, setClock24State] = useState(false);
  const [modules, setModulesState] = useState<ModulePrefs>(DEFAULT_MODULES);

  useEffect(() => applyTheme(theme), [theme]);
  useEffect(() => applyAccent(accent), [accent]);
  useEffect(() => applyTextSize(textSize), [textSize]);

  // Mirrored for the outermost error boundary, which renders above this
  // provider and so cannot read the context.
  useEffect(() => setActiveLanguage(language), [language]);

  // Counts the readings, so a late one never lies over a newer.
  const readings = useRef(0);
  const read = useCallback(() => {
    readings.current += 1;
    const mine = readings.current;
    Promise.all([
      api.getSetting<Language>("language"),
      api.getSetting<NumeralStyle>("numeralStyle"),
      api.getSetting<ThemeMode>("theme"),
      api.getSetting<TextSize>("textSize"),
      api.getSetting<boolean>("weatherEnabled"),
      api.getSetting<boolean>("forexEnabled"),
      api.getSetting<boolean>("newsEnabled"),
      api.getSetting<boolean>("bazarEnabled"),
      api.getSetting<boolean>("rashifalEnabled"),
      api.getSetting<boolean>("radioEnabled"),
      api.getSetting<string>("weatherLocation"),
      api.getSetting<string[]>("weatherPins"),
      api.getSetting<string[]>("forexFavourites"),
      api.getSetting<boolean>("nepseCardEnabled"),
      api.getSetting<boolean>("goldCardEnabled"),
      api.getSetting<boolean>("silverCardEnabled"),
      api.getSetting<boolean>("clocksEnabled"),
      api.getSetting<string[]>("clocks"),
      api.getSetting<boolean>("keeperEnabled"),
      api.getSetting<boolean>("focusEnabled"),
      api.getSetting<boolean>("notesEnabled"),
      api.getSetting<boolean>("toolsEnabled"),
      api.getSetting<boolean>("jobsEnabled"),
      api.getSetting<boolean>("billsEnabled"),
      api.getSetting<boolean>("gamesEnabled"),
      api.getSetting<boolean>("linksEnabled"),
      api.getSetting<boolean>("directoryEnabled"),
      api.getSetting<string[]>("tabBar"),
      api.getSetting<string[]>("moreOrder"),
      api.getSetting<string>("accent"),
      api.getSetting<boolean>("clock24h"),
    ])
      .then(
        ([
          storedLanguage,
          storedNumerals,
          storedTheme,
          storedTextSize,
          weatherEnabled,
          forexEnabled,
          newsEnabled,
          bazarEnabled,
          rashifalEnabled,
          radioEnabled,
          weatherLocation,
          weatherPins,
          forexFavourites,
          nepseCardEnabled,
          goldCardEnabled,
          silverCardEnabled,
          clocksEnabled,
          clocks,
          keeperEnabled,
          focusEnabled,
          notesEnabled,
          toolsEnabled,
          jobsEnabled,
          billsEnabled,
          gamesEnabled,
          linksEnabled,
          directoryEnabled,
          tabBar,
          moreOrder,
          storedAccent,
          storedClock24,
        ]) => {
          if (mine !== readings.current) return;
          // What isn't stored is as it was to begin with: a setting can also
          // be taken back to never having been chosen.
          setClock24State(storedClock24 ?? false);
          setLanguage(storedLanguage ?? DEFAULT_LANGUAGE);
          setNumerals(storedNumerals ?? "devanagari");
          setThemeState(storedTheme === "light" || storedTheme === "dark" ? storedTheme : "system");
          setAccentState(ACCENTS.find((accent) => accent === storedAccent) ?? "marigold");
          setTextSizeState(
            storedTextSize === "small" || storedTextSize === "large" ? storedTextSize : "default",
          );
          setModulesState(
            withHomePlace({
              ...DEFAULT_MODULES,
              ...(weatherEnabled !== null && { weatherEnabled }),
              ...(forexEnabled !== null && { forexEnabled }),
              ...(newsEnabled !== null && { newsEnabled }),
              ...(bazarEnabled !== null && { bazarEnabled }),
              ...(rashifalEnabled !== null && { rashifalEnabled }),
              ...(radioEnabled !== null && { radioEnabled }),
              // A city picked before pins existed becomes the only pin.
              ...(weatherLocation && { weatherLocation, weatherPins: [weatherLocation] }),
              ...(Array.isArray(weatherPins) && weatherPins.length > 0 && { weatherPins }),
              ...(forexFavourites && { forexFavourites }),
              ...(nepseCardEnabled !== null && { nepseCardEnabled }),
              ...(goldCardEnabled !== null && { goldCardEnabled }),
              ...(silverCardEnabled !== null && { silverCardEnabled }),
              // Cities saved before the module switch existed: having picked one
              // is the opt-in. Only an explicitly stored `false` keeps the row
              // hidden, so turning it off in Settings still sticks.
              ...(clocksEnabled !== null
                ? { clocksEnabled }
                : clocks && clocks.length > 0
                  ? { clocksEnabled: true }
                  : {}),
              ...(clocks && { clocks }),
              ...(keeperEnabled !== null && { keeperEnabled }),
              ...(focusEnabled !== null && { focusEnabled }),
              ...(notesEnabled !== null && { notesEnabled }),
              ...(toolsEnabled !== null && { toolsEnabled }),
              ...(jobsEnabled !== null && { jobsEnabled }),
              ...(billsEnabled !== null && { billsEnabled }),
              ...(gamesEnabled !== null && { gamesEnabled }),
              ...(linksEnabled !== null && { linksEnabled }),
              ...(directoryEnabled !== null && { directoryEnabled }),
              ...(Array.isArray(tabBar) && { tabBar: withoutOldDefault(tabBar, moreOrder ?? []) }),
              ...(Array.isArray(moreOrder) && { moreOrder }),
            }),
          );
        },
      )
      .catch(() => {
        /* Not under Tauri: the defaults above stand. */
      });
  }, []);
  useEffect(read, [read]);
  useSettingsChanged(read);

  const persist = useCallback((key: string, value: unknown) => {
    api
      .setSetting(key, value)
      .then(() => api.refreshTray())
      .catch(() => {});
  }, []);

  const setModules = useCallback(
    (value: ModulePrefs | ((current: ModulePrefs) => ModulePrefs)) => {
      setModulesState((current) => {
        const next = withHomePlace(typeof value === "function" ? value(current) : value);
        persist("weatherEnabled", next.weatherEnabled);
        persist("forexEnabled", next.forexEnabled);
        persist("newsEnabled", next.newsEnabled);
        persist("bazarEnabled", next.bazarEnabled);
        persist("rashifalEnabled", next.rashifalEnabled);
        persist("radioEnabled", next.radioEnabled);
        persist("weatherLocation", next.weatherLocation);
        persist("weatherPins", next.weatherPins);
        persist("forexFavourites", next.forexFavourites);
        persist("nepseCardEnabled", next.nepseCardEnabled);
        persist("goldCardEnabled", next.goldCardEnabled);
        persist("silverCardEnabled", next.silverCardEnabled);
        persist("clocksEnabled", next.clocksEnabled);
        persist("clocks", next.clocks);
        persist("keeperEnabled", next.keeperEnabled);
        persist("focusEnabled", next.focusEnabled);
        persist("notesEnabled", next.notesEnabled);
        persist("toolsEnabled", next.toolsEnabled);
        persist("jobsEnabled", next.jobsEnabled);
        persist("billsEnabled", next.billsEnabled);
        persist("gamesEnabled", next.gamesEnabled);
        persist("linksEnabled", next.linksEnabled);
        persist("directoryEnabled", next.directoryEnabled);
        persist("tabBar", next.tabBar);
        persist("moreOrder", next.moreOrder);
        return next;
      });
    },
    [persist],
  );

  const value: Settings = {
    language,
    numerals,
    theme,
    accent,
    textSize,
    clock24,
    modules,
    setLanguage: (next) => {
      setLanguage(next);
      persist("language", next);
    },
    setNumerals: (next) => {
      setNumerals(next);
      persist("numeralStyle", next);
    },
    setTheme: (next) => {
      setThemeState(next);
      persist("theme", next);
    },
    setAccent: (next) => {
      setAccentState(next);
      persist("accent", next);
    },
    setTextSize: (next) => {
      setTextSizeState(next);
      persist("textSize", next);
    },
    setClock24: (next) => {
      setClock24State(next);
      // The tray's clock reads the same setting.
      api
        .setSetting("clock24h", next)
        .then(() => api.refreshTray())
        .catch(() => {});
    },
    setModules,
    t: (key) => translate(key, language),
  };

  return <SettingsContext.Provider value={value}>{children}</SettingsContext.Provider>;
}

export function useSettings(): Settings {
  const value = useContext(SettingsContext);
  if (!value) throw new Error("useSettings must be used inside SettingsProvider");
  return value;
}

export { FOREX_OPTIONS };

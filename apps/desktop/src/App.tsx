import { type ReactNode, useEffect } from "react";
import { MemoryRouter, Route, Routes, useLocation, useNavigate } from "react-router";
import { SWRConfig } from "swr";
import { AssistantSettings } from "./features/assistant/assistant-settings";
import { AssistantWindow } from "./features/assistant/assistant-window";
import { Bazar } from "./features/bazar/bazar";
import { Bills } from "./features/bills/bills";
import { Converter } from "./features/calendar/converter";
import { Dashboard } from "./features/calendar/dashboard";
import { DayDetail } from "./features/calendar/day-detail";
import { Events } from "./features/calendar/events";
import { MiniView } from "./features/calendar/mini-view";
import { Directory } from "./features/directory/directory";
import { BreakCard } from "./features/focus/break-card";
import { Focus } from "./features/focus/focus";
import { Games } from "./features/games/games";
import { Jobs } from "./features/jobs/jobs";
import { Keeper } from "./features/keeper/keeper";
import { PhotoViewer } from "./features/keeper/photo-viewer";
import { Links } from "./features/links/links";
import { SaveCard } from "./features/links/save-card";
import { More } from "./features/more/more";
import { GovernmentUpdateDetail } from "./features/news/government-update-detail";
import { News } from "./features/news/news";
import { Notes } from "./features/notes/notes";
import { NotesWindow } from "./features/notes/notes-window";
import { QuickNote } from "./features/notes/quick-note";
import { StickyNote } from "./features/notes/sticky-note";
import { Radio } from "./features/radio/radio";
import { RadioMiniPlayer } from "./features/radio/radio-mini-player";
import { Rashifal } from "./features/rashifal/rashifal";
import { ReminderCard } from "./features/reminders/reminder-card";
import { Notifications } from "./features/settings/notifications";
import { Settings } from "./features/settings/settings";
import { Tools } from "./features/tools/tools";
import { Weather } from "./features/weather/weather";
import { BackgroundFeedRefresh } from "./shared/components/background-feed-refresh";
import { ErrorBoundary } from "./shared/components/error-boundary";
import { Header } from "./shared/components/header";
import { HeaderSlotProvider } from "./shared/components/header-slot";
import { ResizeEdges } from "./shared/components/resize-edges";
import { TabBar } from "./shared/components/tab-bar";
import { TabDragProvider } from "./shared/components/tab-drag";
import { TabMenuProvider } from "./shared/components/tab-menu";
import { UpdateWindow } from "./shared/components/update-prompt";
import { SettingsProvider, useSettings } from "./shared/context/settings-context";
import { UpdaterProvider } from "./shared/context/updater-context";
import type { translate } from "./shared/lib/i18n";
import { api } from "./shared/lib/ipc";
import { isKept, isMini, setMini, useMini } from "./shared/lib/popover-kept";
import { useRadioOrders } from "./shared/lib/radio-remote";
import { persistentCacheProvider } from "./shared/lib/swr-cache";
import { track } from "./shared/lib/usage";

type TranslationKey = Parameters<typeof translate>[0];

const ROUTES = [
  { path: "/", titleKey: "screen.today", element: <Dashboard /> },
  { path: "/converter", titleKey: "screen.date-converter", element: <Converter /> },
  { path: "/day", titleKey: "screen.date-details", element: <DayDetail /> },
  { path: "/events", titleKey: "screen.upcoming", element: <Events /> },
  { path: "/weather", titleKey: "screen.weather", element: <Weather /> },
  { path: "/news", titleKey: "screen.news", element: <News /> },
  {
    path: "/news/government",
    titleKey: "screen.official-update",
    element: <GovernmentUpdateDetail />,
  },
  { path: "/bazar", titleKey: "screen.bazar", element: <Bazar /> },
  { path: "/rashifal", titleKey: "screen.rashifal", element: <Rashifal /> },
  { path: "/radio", titleKey: "screen.radio", element: <Radio /> },
  { path: "/directory", titleKey: "screen.directory", element: <Directory /> },
  { path: "/tools", titleKey: "screen.tools", element: <Tools /> },
  { path: "/focus", titleKey: "screen.focus", element: <Focus /> },
  { path: "/notes", titleKey: "screen.notes", element: <Notes /> },
  { path: "/keeper", titleKey: "screen.keeper", element: <Keeper /> },
  { path: "/jobs", titleKey: "screen.jobs", element: <Jobs /> },
  { path: "/bills", titleKey: "screen.bills", element: <Bills /> },
  { path: "/games", titleKey: "screen.games", element: <Games /> },
  { path: "/links", titleKey: "screen.links", element: <Links /> },
  { path: "/more", titleKey: "screen.more", element: <More /> },
  { path: "/settings", titleKey: "screen.settings", element: <Settings /> },
  {
    path: "/settings/assistant",
    titleKey: "assistant.name",
    element: <AssistantSettings />,
  },
  {
    path: "/settings/notifications",
    titleKey: "screen.notifications",
    element: <Notifications />,
  },
] as const satisfies readonly { path: string; titleKey: TranslationKey; element: ReactNode }[];

function TrayNavigation() {
  const navigate = useNavigate();

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<string>("sajilo://navigate", (event) => {
          // A screen was asked for (a reminder's Open, the tray menu): the
          // mini strip has no screens, so it opens the full view first.
          if (isMini()) setMini(false);
          // Asked for again, so a screen that is open already goes to the
          // part that was asked for now; see `PARTS`.
          navigate(event.payload, { state: { asked: Date.now() } });
        }),
      )
      .then((stop) => {
        unlisten = stop;
      })
      .catch(() => {});

    return () => unlisten?.();
  }, [navigate]);

  return null;
}

/** Screens that read which part of them to open once, when they are opened. */
const PARTS: readonly string[] = ["/bazar", "/tools", "/bills", "/games"];

/** Tells the shell when the pointer enters or leaves the popover. The page
 * always knows, even where the shell cannot read the pointer (a Wayland
 * session), and the shell needs it to tell a click away from a stray
 * focus-out; see `window::hide_on_blur`. */
function ReportPointer() {
  useEffect(() => {
    const root = document.documentElement;
    const enter = () => api.popoverPointer(true).catch(() => {});
    const leave = () => api.popoverPointer(false).catch(() => {});
    root.addEventListener("mouseenter", enter);
    root.addEventListener("mouseleave", leave);
    return () => {
      root.removeEventListener("mouseenter", enter);
      root.removeEventListener("mouseleave", leave);
    };
  }, []);

  return null;
}

/** Counts each screen as it opens, for the daily usage report. */
function TrackScreens() {
  const { pathname } = useLocation();
  useEffect(() => {
    const name = pathname === "/" ? "today" : pathname.slice(1).replaceAll("/", "-");
    track(`screen.${name}`);
  }, [pathname]);
  return null;
}

/** Escape dismisses the popover, the way a menu-bar panel is expected to close.
 *
 * Clicking away closes it too. On Linux the shell reads a focus-out as a click
 * away only when it looks like one (see `window::hide_on_blur`), so Escape is
 * the dismissal that never depends on the compositor.
 *
 * Not while it is pinned: a pinned popover stays until it is unpinned or put
 * away from the tray, and an Escape meant for a field or a menu inside it
 * used to close the whole window. */
function DismissOnEscape() {
  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented || isKept()) return;
      api.hidePopover().catch(() => {});
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  return null;
}

/** Plays what another window asks for; the radio itself lives here. */
function RadioOrders() {
  useRadioOrders();
  return null;
}

function Shell() {
  const { t } = useSettings();
  const location = useLocation();
  const screenKey = (path: string) =>
    PARTS.includes(path) ? `${path} ${location.state?.asked ?? ""}` : path;
  const mini = useMini();

  return (
    <div className="app-window flex flex-col">
      <TrayNavigation />
      <DismissOnEscape />
      <ReportPointer />
      <TrackScreens />
      <RadioOrders />
      <ResizeEdges />
      {mini && <MiniView />}
      {/* Hidden rather than unmounted while mini, like the window itself:
          the radio keeps playing and every screen is as it was left. */}
      <div className="flex min-h-0 flex-1 flex-col" hidden={mini}>
        <TabDragProvider>
          <TabMenuProvider>
            <Routes location={location}>
              {ROUTES.map((route) => (
                <Route
                  key={route.path}
                  path={route.path}
                  element={
                    // Keyed so each screen gets its own scroll box: otherwise React
                    // reuses one, and a tab opens as far down as the last was left.
                    <div
                      key={screenKey(route.path)}
                      className="flex min-h-0 min-w-0 flex-1 flex-col"
                    >
                      {route.path !== "/" && <Header title={t(route.titleKey)} />}
                      <main
                        className={`min-w-0 flex-1 overflow-x-hidden overflow-y-auto ${
                          route.path === "/" ? "p-3" : "p-2.5"
                        }`}
                      >
                        <ErrorBoundary key={route.path}>{route.element}</ErrorBoundary>
                      </main>
                    </div>
                  }
                />
              ))}
            </Routes>
            <RadioMiniPlayer />
            <TabBar />
          </TabMenuProvider>
        </TabDragProvider>
      </div>
    </div>
  );
}

/**
 * `initialEntries` exists for the landing page, which renders this same app —
 * not a mock of it — one screen per carousel slide, against a recorded IPC
 * layer. The popover itself never passes it and opens on "/" as always.
 */
export function App({ initialEntries }: { initialEntries?: string[] } = {}) {
  const surface = new URLSearchParams(window.location.search).get("surface");
  const isUpdateWindow = surface === "update";

  // Focus's break card runs in its own small window; see `commands::focus`.
  if (surface === "break") {
    return (
      <ErrorBoundary>
        <SettingsProvider>
          <BreakCard />
        </SettingsProvider>
      </ErrorBoundary>
    );
  }

  // Festival, day plan, Keeper, IPO and SIP reminders shown as a card; see
  // `commands::reminder_card`.
  if (surface === "reminder") {
    return (
      <ErrorBoundary>
        <SettingsProvider>
          <ReminderCard />
        </SettingsProvider>
      </ErrorBoundary>
    );
  }

  // What "Save copied link" shows; see `commands::link_card`.
  if (surface === "save-link") {
    return (
      <ErrorBoundary>
        <SettingsProvider>
          <SaveCard />
        </SettingsProvider>
      </ErrorBoundary>
    );
  }

  // Notes outside the popover; see `commands::note_windows`.
  if (surface === "notes-window" || surface === "sticky" || surface === "quick-note") {
    return (
      <ErrorBoundary>
        <SettingsProvider>
          {surface === "notes-window" ? (
            <NotesWindow />
          ) : surface === "sticky" ? (
            <StickyNote />
          ) : (
            <QuickNote />
          )}
        </SettingsProvider>
      </ErrorBoundary>
    );
  }

  // A request, typed or spoken, over any app; see `commands::assistant`.
  if (surface === "assistant") {
    return (
      <ErrorBoundary>
        <SettingsProvider>
          <AssistantWindow />
        </SettingsProvider>
      </ErrorBoundary>
    );
  }

  // Keeper's photo viewer runs in its own window; see `open_keeper_viewer`.
  if (surface === "viewer") {
    return (
      <ErrorBoundary>
        <SettingsProvider>
          <PhotoViewer />
        </SettingsProvider>
      </ErrorBoundary>
    );
  }

  if (isUpdateWindow) {
    return (
      <ErrorBoundary>
        <SettingsProvider>
          <UpdaterProvider mode="owner">
            <UpdateWindow />
          </UpdaterProvider>
        </SettingsProvider>
      </ErrorBoundary>
    );
  }

  return (
    <MemoryRouter initialEntries={initialEntries}>
      <ErrorBoundary>
        <SWRConfig value={{ provider: persistentCacheProvider }}>
          <SettingsProvider>
            <UpdaterProvider mode="mirror">
              <BackgroundFeedRefresh />
              <HeaderSlotProvider>
                <Shell />
              </HeaderSlotProvider>
            </UpdaterProvider>
          </SettingsProvider>
        </SWRConfig>
      </ErrorBoundary>
    </MemoryRouter>
  );
}

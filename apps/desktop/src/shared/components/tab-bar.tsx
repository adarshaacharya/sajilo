import { motion } from "motion/react";
import { type ReactNode, useEffect, useState } from "react";
import { NavLink, useLocation } from "react-router";
import { useSettings } from "../context/settings-context";
import * as player from "../lib/audio";
import { spring } from "../lib/motion";
import { tabLayout } from "../lib/tab-layout";
import { Equalizer } from "./equalizer";
import { Icon, type IconName } from "./icon";
import { DROP_BAR, DROP_MORE, useTabDrag } from "./tab-drag";
import { useTabMenu } from "./tab-menu";

type LabelKey = Parameters<ReturnType<typeof useSettings>["t"]>[0];

export const TABS: readonly {
  to: string;
  labelKey: LabelKey;
  icon: IconName;
  module:
    | "newsEnabled"
    | "bazarEnabled"
    | "rashifalEnabled"
    | "radioEnabled"
    | "keeperEnabled"
    | "focusEnabled"
    | "notesEnabled"
    | "directoryEnabled"
    | "toolsEnabled"
    | "jobsEnabled"
    | "billsEnabled"
    | "gamesEnabled"
    | "linksEnabled"
    | null;
}[] = [
  { to: "/", labelKey: "tab.today", icon: "today", module: null },
  { to: "/news", labelKey: "screen.news", icon: "news", module: "newsEnabled" },
  { to: "/bazar", labelKey: "tab.bazar", icon: "bazar", module: "bazarEnabled" },
  { to: "/rashifal", labelKey: "tab.rashifal", icon: "rashifal", module: "rashifalEnabled" },
  { to: "/radio", labelKey: "tab.radio", icon: "radio", module: "radioEnabled" },
  { to: "/directory", labelKey: "tab.directory", icon: "government", module: "directoryEnabled" },
  { to: "/tools", labelKey: "tab.tools", icon: "tools", module: "toolsEnabled" },
  { to: "/focus", labelKey: "tab.focus", icon: "focus", module: "focusEnabled" },
  { to: "/notes", labelKey: "tab.notes", icon: "notes", module: "notesEnabled" },
  { to: "/keeper", labelKey: "tab.keeper", icon: "keeper", module: "keeperEnabled" },
  { to: "/jobs", labelKey: "tab.jobs", icon: "briefcase", module: "jobsEnabled" },
  { to: "/bills", labelKey: "tab.bills", icon: "bills", module: "billsEnabled" },
  { to: "/games", labelKey: "tab.games", icon: "games", module: "gamesEnabled" },
  { to: "/links", labelKey: "tab.links", icon: "link", module: "linksEnabled" },
];

export function TabBar() {
  const { t, modules } = useSettings();
  const { pathname } = useLocation();
  const [radioPlaying, setRadioPlaying] = useState(false);
  const [radioMinimized, setRadioMinimized] = useState(false);
  // With the mini player tucked away, the tab is the only sign a station is
  // loaded — so it takes over the equalizer. Still bars mean paused.
  const radioInTab = radioMinimized && pathname !== "/radio";

  useEffect(
    () =>
      player.subscribe((state) => {
        setRadioPlaying(Boolean(state.nowPlaying && state.isPlaying));
        setRadioMinimized(Boolean(state.nowPlaying && state.miniPlayerMinimized));
      }),
    [],
  );

  const { bar, more } = tabLayout(TABS, modules);
  // Today alone is nowhere to go: no bar at all. Settings › Customize, from
  // the gear, brings tabs back.
  if (bar.length === 1 && more.length === 0) return null;
  // More is lit while one of the tabs it holds is open.
  const inMore = pathname === "/more" || more.some((tab) => pathname.startsWith(tab.to));
  // Radio playing from under More still shows its equalizer, on More.
  const radioUnderMore = radioInTab && more.some((tab) => tab.to === "/radio");

  const item = (active: boolean, icon: ReactNode, label: string) => (
    <>
      {active && (
        <motion.span layoutId="tab-pill" className="tab-indicator" transition={spring.tab} />
      )}
      <span
        className={`relative z-[1] flex flex-col items-center gap-0.5 transition-colors duration-200 ${
          active
            ? "text-[color:var(--color-accent-mark)]"
            : "text-text-muted hover:text-text-secondary"
        }`}
      >
        {icon}
        <span className="w-full truncate px-0.5 text-center text-[10px] leading-none font-medium">
          {label}
        </span>
      </span>
    </>
  );

  return (
    <nav className="tab-bar flex shrink-0 gap-0.5 px-1 py-1">
      {bar.map((tab) => (
        <DragTab key={tab.to} to={tab.to} drop={`${DROP_BAR}${tab.to}`} drag={tab.to !== "/"}>
          {({ isActive }) =>
            item(
              isActive,
              tab.to === "/radio" && radioInTab ? (
                <span className="flex size-4 items-center justify-center">
                  <Equalizer isPlaying={radioPlaying} />
                </span>
              ) : (
                <Icon name={tab.icon} />
              ),
              t(tab.labelKey),
            )
          }
        </DragTab>
      ))}
      {more.length > 0 && (
        <DragTab to="/more" drop={`${DROP_MORE}button`} drag={false}>
          {() =>
            item(
              inMore,
              radioUnderMore ? (
                <span className="flex size-4 items-center justify-center">
                  <Equalizer isPlaying={radioPlaying} />
                </span>
              ) : (
                <Icon name="ellipsis" />
              ),
              t("tab.more"),
            )
          }
        </DragTab>
      )}
    </nav>
  );
}

/**
 * A tab on the bar: a link that can also be dragged to another place on the
 * bar or under More, and that takes a tab dropped on it (see `TabDragProvider`).
 * A right-click opens its menu (see `TabMenuProvider`).
 */
function DragTab({
  to,
  drop,
  drag,
  children,
}: {
  to: string;
  drop: string;
  drag: boolean;
  children: (state: { isActive: boolean }) => ReactNode;
}) {
  const { ref, handlers, isDragging, isOver } = useTabDrag(to, drop, drag);
  const menu = useTabMenu();
  return (
    <NavLink
      ref={ref}
      to={to}
      end={to === "/"}
      // The browser's own link drag would take the gesture first.
      draggable={false}
      {...handlers}
      onContextMenu={menu(to)}
      className={`tab-link flex flex-1 flex-col items-center gap-0.5 rounded-lg py-1${
        to === "/more" ? " is-more" : ""
      }${isDragging ? " is-dragging" : ""}${isOver ? " is-drop" : ""}`}
    >
      {children}
    </NavLink>
  );
}

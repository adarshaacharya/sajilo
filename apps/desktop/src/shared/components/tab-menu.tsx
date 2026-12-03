import {
  createContext,
  type MouseEvent,
  type ReactNode,
  useCallback,
  useContext,
  useMemo,
  useState,
} from "react";
import { useLocation, useNavigate } from "react-router";
import { useSettings } from "../context/settings-context";
import { placeTab, type TabGroup } from "../lib/tab-arrange";
import { Menu, MenuItem } from "./menu";
import { TABS } from "./tab-bar";
import { type Toast, ToastBar } from "./toast";

/** Where the menu opens: above a tab on the bar, below a row under More. */
interface Opened {
  to: string;
  x: number;
  y: number;
  up: boolean;
}

/** The menu's `min-width`, to keep it inside the window. */
const MENU_WIDTH = 190;
/** About three items' height: a row lower than this opens its menu upward. */
const MENU_ROOM = 140;

const TabMenuContext = createContext<(event: MouseEvent<HTMLElement>, to: string) => void>(
  () => {},
);

/**
 * A right-click on a tab, on the bar or under More, moves it without a trip
 * to Settings: to the bar, to More, or hidden, with Undo for the last. Today
 * can't move, so its menu is only the way to Settings › Customize, which stays
 * the place to arrange everything at once.
 */
export function TabMenuProvider({ children }: { children: ReactNode }) {
  const { t, modules, setModules } = useSettings();
  const navigate = useNavigate();
  const { pathname } = useLocation();
  const [opened, setOpened] = useState<Opened | null>(null);
  const [toast, setToast] = useState<Toast | null>(null);
  const close = useCallback(() => setOpened(null), []);
  const dismissToast = useCallback(() => setToast(null), []);

  const open = useCallback((event: MouseEvent<HTMLElement>, to: string) => {
    event.preventDefault();
    const rect = event.currentTarget.getBoundingClientRect();
    const onBar = event.currentTarget.closest(".tab-bar") !== null;
    // From the keyboard there is no pointer: open at the tab itself.
    const x = event.clientX || rect.left + rect.width / 2;
    const below = event.clientY || rect.bottom;
    const up = onBar || below > window.innerHeight - MENU_ROOM;
    setOpened({ to, x, y: onBar ? rect.top - 6 : up ? below - 2 : below + 2, up });
  }, []);

  const tab = opened ? TABS.find((item) => item.to === opened.to) : undefined;

  const move = (to: string, group: TabGroup) => {
    close();
    const before = modules;
    setModules((current) => placeTab(current, TABS, to, group) ?? current);
    const hidden = TABS.find((item) => item.to === to);
    if (group !== "hidden" || !hidden?.module) return;
    if (pathname.startsWith(to)) navigate("/");
    const module = hidden.module;
    setToast({
      text: t("tabmenu.hidden").replace("{tab}", t(hidden.labelKey)),
      action: {
        label: t("notes.undo"),
        run: () =>
          setModules((current) => ({
            ...current,
            tabBar: before.tabBar,
            moreOrder: before.moreOrder,
            [module]: true,
          })),
      },
    });
  };

  const items: { label: string; run: () => void; danger?: boolean }[] = [];
  if (tab && tab.to !== "/") {
    if (placeTab(modules, TABS, tab.to, "bar"))
      items.push({ label: t("customize.to-bar"), run: () => move(tab.to, "bar") });
    if (placeTab(modules, TABS, tab.to, "more"))
      items.push({ label: t("customize.to-more"), run: () => move(tab.to, "more") });
    if (tab.module)
      items.push({ label: t("customize.hide"), run: () => move(tab.to, "hidden"), danger: true });
  }

  return (
    <TabMenuContext.Provider value={open}>
      {children}
      {opened && (
        <div
          className="tab-menu"
          style={{
            left: Math.max(
              8,
              Math.min(opened.x - MENU_WIDTH / 2, window.innerWidth - MENU_WIDTH - 8),
            ),
            ...(opened.up ? { bottom: window.innerHeight - opened.y } : { top: opened.y }),
          }}
        >
          <Menu onClose={close}>
            {items.map((item) => (
              <MenuItem
                key={item.label}
                label={item.label}
                danger={item.danger}
                onClick={item.run}
              />
            ))}
            {items.length > 0 && <div className="notes-menu__divider" />}
            <MenuItem
              label={t("tabmenu.arrange")}
              onClick={() => {
                close();
                navigate("/settings?tab=modules");
              }}
            />
          </Menu>
        </div>
      )}
      <ToastBar toast={toast} onDone={dismissToast} />
    </TabMenuContext.Provider>
  );
}

/** `onContextMenu` for a tab: opens its menu. */
export function useTabMenu() {
  const open = useContext(TabMenuContext);
  return useMemo(() => (to: string) => (event: MouseEvent<HTMLElement>) => open(event, to), [open]);
}

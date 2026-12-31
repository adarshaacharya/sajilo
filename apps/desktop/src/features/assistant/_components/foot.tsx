import { createContext, type ReactNode, useContext } from "react";
import { createPortal } from "react-dom";
import { Icon, type IconName } from "../../../shared/components/icon";
import { KEY_LABELS, type Key, useKey } from "../_lib/keys";
import { ACT, TONES } from "./styles";

/** The window's last row, where every step puts what can be done next. */
export const FootPlace = createContext<HTMLElement | null>(null);

/** Puts its actions in the window's last row, from wherever they are known. */
export function Foot({ children }: { children: ReactNode }) {
  const place = useContext(FootPlace);
  return place && createPortal(children, place);
}

/** Something to do next, with the key that does it beside it. */
export function Action({
  label,
  icon,
  shortcut,
  tone = "quiet",
  disabled,
  onPress,
}: {
  label: string;
  icon?: IconName;
  shortcut?: Key;
  /** `main` is the likely next step, `gold` the yes to a change. */
  tone?: "quiet" | "main" | "gold";
  disabled?: boolean;
  onPress: () => void;
}) {
  useKey(shortcut, onPress, !disabled);
  return (
    <button type="button" className={`${ACT} ${TONES[tone]}`} disabled={disabled} onClick={onPress}>
      {icon && <Icon name={icon} className="size-3.5 shrink-0" />}
      <span className="truncate">{label}</span>
      {shortcut && <KeyCap gold={tone === "gold"}>{KEY_LABELS[shortcut]}</KeyCap>}
    </button>
  );
}

/** A key as it is printed, beside what it does. */
export function KeyCap({ gold, children }: { gold?: boolean; children: ReactNode }) {
  return (
    <kbd
      className={`min-w-5 shrink-0 rounded-[5px] px-[5px] text-center font-(family-name:--font-ui) text-[10px] leading-[18px] font-medium ${gold ? "bg-black/14" : "bg-text/9 text-text-secondary"}`}
    >
      {children}
    </kbd>
  );
}

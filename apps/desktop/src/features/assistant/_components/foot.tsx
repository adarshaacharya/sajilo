import { createContext, type ReactNode, useContext } from "react";
import { createPortal } from "react-dom";
import { Icon, type IconName } from "../../../shared/components/icon";
import { KEY_LABELS, type Key, useKey } from "../_lib/keys";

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
    <button
      type="button"
      className={`assistant__act assistant__act--${tone}`}
      disabled={disabled}
      onClick={onPress}
    >
      {icon && <Icon name={icon} className="size-3.5 shrink-0" />}
      <span className="truncate">{label}</span>
      {shortcut && <kbd className="assistant__key">{KEY_LABELS[shortcut]}</kbd>}
    </button>
  );
}

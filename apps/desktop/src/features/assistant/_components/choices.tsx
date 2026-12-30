import { type ReactNode, useEffect } from "react";
import { Icon, type IconName } from "../../../shared/components/icon";
import { KEY_LABELS, useKey } from "../_lib/keys";
import { KeyCap } from "./foot";
import { CHOICE } from "./styles";

export interface Choice {
  id: string;
  label: ReactNode;
  /** What it leads to, in a few words, where the label alone could mislead. */
  note?: ReactNode;
  icon?: IconName;
  pick: () => void;
}

/** One thing it could be, or a few: each a click or its number, and a single
 * one also Enter, unless picking it is a yes to a change. */
export function Choices({
  title,
  about,
  choices,
  changes = false,
}: {
  title: ReactNode;
  about?: string;
  choices: Choice[];
  /** Picking one changes what is saved. */
  changes?: boolean;
}) {
  const only = choices.length === 1 && !changes ? choices[0] : undefined;
  useKey("enter", () => only?.pick(), Boolean(only));

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.isComposing || event.defaultPrevented || event.repeat) return;
      if (event.metaKey || event.ctrlKey || event.altKey || isTyping(event.target)) return;
      // 1, 2, 3 or १, २, ३, whichever the keyboard types.
      const number = Number(
        event.key.replace(/[०-९]/, (digit) => String("०१२३४५६७८९".indexOf(digit))),
      );
      const picked = choices[number - 1];
      if (!picked) return;
      event.preventDefault();
      picked.pick();
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [choices]);

  return (
    <section aria-live="polite">
      <h1 className="text-text-secondary">{title}</h1>
      {about && <p className="text-text-muted">{about}</p>}
      <ul className="mt-1.5 space-y-1.5">
        {choices.map((choice, index) => (
          <li key={choice.id}>
            <button type="button" className={CHOICE} onClick={choice.pick}>
              {choice.icon && <Icon name={choice.icon} className="size-4 shrink-0" />}
              <span className="min-w-0 flex-1">
                <span className="block text-[15px] leading-[22px] font-medium wrap-anywhere">
                  {choice.label}
                </span>
                {choice.note && <span className="block text-text-secondary">{choice.note}</span>}
              </span>
              <KeyCap>{only ? KEY_LABELS.enter : index + 1}</KeyCap>
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** A number typed into the next request is part of it. Over what was asked,
 * still selected whole, it picks. */
function isTyping(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLInputElement)) return false;
  const { selectionStart, selectionEnd, value } = target;
  return !(selectionStart === 0 && selectionEnd === value.length);
}

import { type KeyboardEvent, useCallback, useEffect, useRef, useState } from "react";
import { Menu, MenuItem } from "../../../shared/components/menu";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import type { TypingPiece } from "../../../types/api/TypingPiece";

export interface PickedWord {
  key: string;
  typed: string;
  spelling: string;
}

/** The open menu: whose word, what it offers, and where it sits. */
interface Opened extends PickedWord {
  choices: string[];
  left: number;
  top?: number;
  bottom?: number;
}

/** The menu's `min-width`, to keep it inside the window. */
const MENU_WIDTH = 190;
/** One item's height, to tell whether the menu fits below its word. */
const ITEM_HEIGHT = 34;
const GAP = 4;

/** The word `by` places from `from` among those shown. */
function neighbour(from: HTMLElement, by: number): HTMLElement | undefined {
  const words = [...(from.parentElement?.querySelectorAll<HTMLElement>(".typed-word") ?? [])];
  return words[words.indexOf(from) + by];
}

/**
 * The Nepali text, each word of it a way to its other spellings. Words are
 * spans, not buttons, so the text still selects and wraps as text. The whole
 * text is one Tab stop; the arrow keys move between words.
 */
export function NepaliWords({
  pieces,
  keepEnglish,
  onPick,
}: {
  pieces: TypingPiece[];
  keepEnglish: boolean;
  onPick: (picked: PickedWord) => void;
}) {
  const { t } = useSettings();
  const [opened, setOpened] = useState<Opened | null>(null);
  const word = useRef<HTMLElement | null>(null);
  const menu = useRef<HTMLDivElement>(null);
  const firstKey = pieces.find((piece) => piece.key)?.key;

  const close = useCallback(() => setOpened(null), []);

  // Other words, or none: a menu for what stood here before means nothing.
  // biome-ignore lint/correctness/useExhaustiveDependencies: closes on new text.
  useEffect(close, [pieces, close]);

  const isOpen = opened !== null;
  useEffect(() => {
    if (!isOpen) return;
    menu.current?.querySelector<HTMLElement>("[role=menuitem]")?.focus();
    // It is placed once, by its word, so it goes when the word moves away.
    window.addEventListener("scroll", close, true);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("scroll", close, true);
      window.removeEventListener("resize", close);
    };
  }, [isOpen, close]);

  const open = async (element: HTMLElement, piece: TypingPiece) => {
    // The end of dragging a selection across words, not a click on one.
    if (window.getSelection()?.isCollapsed === false) return;
    const { typed, key, text: spelling } = piece;
    if (!typed || !key) return;
    const offered = await api.typingChoices(typed, keepEnglish).catch((): string[] => []);
    if (!offered?.length || !element.isConnected) return;
    // One chosen earlier may no longer be offered; it still shows as chosen.
    const choices = offered.includes(spelling) ? offered : [spelling, ...offered];
    const rect = element.getBoundingClientRect();
    const fits = rect.bottom + choices.length * ITEM_HEIGHT + GAP * 3 < window.innerHeight;
    word.current = element;
    setOpened({
      key,
      typed,
      spelling,
      choices,
      left: Math.max(8, Math.min(rect.left, window.innerWidth - MENU_WIDTH - 8)),
      ...(fits ? { top: rect.bottom + GAP } : { bottom: window.innerHeight - rect.top + GAP }),
    });
  };

  const onWordKey = (event: KeyboardEvent<HTMLElement>, piece: TypingPiece) => {
    if (event.key === "Enter" || event.key === " ") {
      event.preventDefault();
      void open(event.currentTarget, piece);
    } else if (event.key === "ArrowRight" || event.key === "ArrowLeft") {
      event.preventDefault();
      neighbour(event.currentTarget, event.key === "ArrowRight" ? 1 : -1)?.focus();
    }
  };

  const onMenuKey = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key === "Escape") word.current?.focus();
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return;
    event.preventDefault();
    const items = [...(menu.current?.querySelectorAll<HTMLElement>("[role=menuitem]") ?? [])];
    const at = items.indexOf(document.activeElement as HTMLElement);
    const next = at + (event.key === "ArrowDown" ? 1 : -1);
    items[(next + items.length) % items.length]?.focus();
  };

  return (
    <>
      {pieces.map((piece, at) =>
        piece.key ? (
          // biome-ignore lint/a11y/useSemanticElements: a button's text can't be selected with the rest.
          <span
            key={piece.key}
            role="button"
            tabIndex={piece.key === firstKey ? 0 : -1}
            aria-haspopup="menu"
            aria-expanded={opened?.key === piece.key}
            className={`typed-word${opened?.key === piece.key ? " is-open" : ""}`}
            onClick={(event) => void open(event.currentTarget, piece)}
            onKeyDown={(event) => onWordKey(event, piece)}
          >
            {piece.text}
          </span>
        ) : (
          // biome-ignore lint/suspicious/noArrayIndexKey: plain text has no identity but its place.
          <span key={`between-${at}`}>{piece.text}</span>
        ),
      )}
      {opened && (
        // biome-ignore lint/a11y/noStaticElementInteractions: moves focus among the menu's own items.
        <div
          ref={menu}
          className="typing-menu"
          style={{ left: opened.left, top: opened.top, bottom: opened.bottom }}
          onKeyDown={onMenuKey}
        >
          <Menu onClose={close} label={t("typing.other-spellings")}>
            {opened.choices.map((choice) => (
              <MenuItem
                key={choice}
                label={choice}
                checked={choice === opened.spelling}
                onClick={() => {
                  close();
                  word.current?.focus();
                  if (choice !== opened.spelling)
                    onPick({ key: opened.key, typed: opened.typed, spelling: choice });
                }}
              />
            ))}
          </Menu>
        </div>
      )}
    </>
  );
}

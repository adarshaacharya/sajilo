import { type RefObject, useEffect } from "react";

/**
 * Where a request is typed, and where what was asked or heard can be read and
 * put right. One line, and more of them as it gets longer, up to where the
 * style stops it; past that it scrolls.
 *
 * It holds one sentence, never lines: Enter asks.
 */
export function RequestBox({
  box,
  text,
  most,
  label,
  onText,
}: {
  box: RefObject<HTMLTextAreaElement | null>;
  text: string;
  most: number;
  label: string;
  onText: (text: string) => void;
}) {
  useEffect(() => {
    const element = box.current;
    if (!element) return;
    // Here and not at the key itself: an Enter that something else in the
    // window took, or that confirmed a word in a Nepali input method, never
    // becomes a new line.
    const onBeforeInput = (event: InputEvent) => {
      if (event.inputType !== "insertLineBreak" && event.inputType !== "insertParagraph") return;
      event.preventDefault();
      element.form?.requestSubmit();
    };
    element.addEventListener("beforeinput", onBeforeInput);
    return () => element.removeEventListener("beforeinput", onBeforeInput);
  }, [box]);
  return (
    // The same words again, unseen, are what makes the box as tall as them.
    <div
      data-text={`${text} `}
      className="grid max-h-[156px] text-[16px] leading-[26px] wrap-break-word whitespace-pre-wrap after:invisible after:col-start-1 after:row-start-1 after:max-h-[156px] after:min-w-0 after:overflow-hidden after:content-[attr(data-text)]"
    >
      <textarea
        ref={box}
        rows={1}
        value={text}
        maxLength={most}
        onChange={(event) => onText(event.target.value.replace(/\s*[\r\n]+\s*/g, " "))}
        aria-label={label}
        autoComplete="off"
        spellCheck={false}
        className="col-start-1 row-start-1 max-h-[156px] w-full min-w-0 resize-none overflow-x-hidden overflow-y-auto bg-transparent outline-none [scrollbar-width:none] select-text selection:bg-text/14 focus-visible:shadow-none [&::-webkit-scrollbar]:hidden"
      />
    </div>
  );
}

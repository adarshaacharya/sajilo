import { useEffect, useState } from "react";
import { Icon, type IconName } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import { KeyCap } from "./foot";
import { ACT, TONES } from "./styles";

const CHANGES_MS = 3400;

/** What it is for, then real requests one after the other, where the user's
 * own will be. From the start again each time the window is opened. The requests
 * are among those checked in `fixtures/assistant/everyday.tsv`. */
export function ExampleRequest() {
  const { t } = useSettings();
  const [at, setAt] = useState(0);
  useEffect(() => {
    let timer = 0;
    const start = () => {
      window.clearInterval(timer);
      setAt(0);
      timer = window.setInterval(() => setAt((now) => now + 1), CHANGES_MS);
    };
    start();
    window.addEventListener("focus", start);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", start);
    };
  }, []);
  const examples = [
    t("assistant.example-time"),
    t("assistant.example-plan"),
    t("assistant.example-day"),
    t("assistant.example-weather"),
  ];
  const example = at > 0 && examples[(at - 1) % examples.length];
  return (
    <p
      className="pointer-events-none absolute inset-0 flex items-center gap-1.5 overflow-hidden text-[16px] leading-[26px] whitespace-nowrap text-text-muted"
      aria-hidden="true"
    >
      {example ? (
        <>
          {t("assistant.ask-colon")}{" "}
          <span
            key={at}
            className="animate-[assistant-rise_350ms_cubic-bezier(0.2,0.8,0.2,1)] truncate"
          >
            “{example}”
          </span>
        </>
      ) : (
        t("assistant.placeholder")
      )}
    </p>
  );
}

/** What most open it for. Answered at once: nothing has to be understood. */
export const READY: {
  look: "day" | "nepse" | "weather";
  icon: IconName;
  label: "assistant.todays-date" | "assistant.nepse" | "screen.weather";
  asks: "assistant.ask-day" | "assistant.ask-nepse" | "assistant.ask-weather";
}[] = [
  { look: "day", icon: "calendar", label: "assistant.todays-date", asks: "assistant.ask-day" },
  { look: "nepse", icon: "interest", label: "assistant.nepse", asks: "assistant.ask-nepse" },
  { look: "weather", icon: "weather", label: "screen.weather", asks: "assistant.ask-weather" },
];

export type Ready = (typeof READY)[number];

export type ReadyLook = Extract<AssistantLook, { kind: Ready["look"] }>;

export function ReadyRow({
  picked,
  onPick,
}: {
  /** The one the arrow keys are on; -1 for none. */
  picked: number;
  onPick: (ready: Ready) => void;
}) {
  const { t } = useSettings();
  return (
    <>
      {READY.map((ready, index) => (
        <button
          type="button"
          // The keyboard stays in the bar; the arrow keys pick one of these.
          tabIndex={-1}
          key={ready.look}
          className={`${ACT} ${index === picked ? "bg-text/9 text-text" : TONES.quiet}`}
          onClick={() => onPick(ready)}
        >
          <Icon name={ready.icon} className="size-4 shrink-0 text-accent-mark" />
          {t(ready.label)}
          {index === picked && <KeyCap>↵</KeyCap>}
        </button>
      ))}
      <span className="flex-1" />
      {picked < 0 && <KeyCap>↓</KeyCap>}
    </>
  );
}

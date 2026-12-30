import { useEffect, useState } from "react";
import { Icon, type IconName } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import type { AssistantLook } from "../../../types/api/AssistantLook";

const CHANGES_MS = 3400;

/** What it is for, then real requests one after the other, where the user's
 * own will be. Each is one of those checked in
 * `fixtures/assistant/everyday.tsv`. */
export function ExampleRequest() {
  const { t } = useSettings();
  const [at, setAt] = useState(0);
  useEffect(() => {
    const timer = window.setInterval(() => setAt((now) => now + 1), CHANGES_MS);
    return () => window.clearInterval(timer);
  }, []);
  const examples = [
    t("assistant.example-time"),
    t("assistant.example-plan"),
    t("assistant.example-day"),
    t("assistant.example-weather"),
  ];
  const example = at > 0 && examples[(at - 1) % examples.length];
  return (
    <p className="assistant__example" aria-hidden="true">
      {example ? (
        <>
          {t("assistant.ask-colon")} <span key={at}>“{example}”</span>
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
          className={`assistant__act${index === picked ? " is-picked" : ""}`}
          onClick={() => onPick(ready)}
        >
          <Icon name={ready.icon} className="size-4 shrink-0 text-accent-mark" />
          {t(ready.label)}
          {index === picked && <kbd className="assistant__key">↵</kbd>}
        </button>
      ))}
      <span className="flex-1" />
      {picked < 0 && <span className="assistant__key">↓</span>}
    </>
  );
}

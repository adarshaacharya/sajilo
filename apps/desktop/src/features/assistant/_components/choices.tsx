import type { ReactNode } from "react";
import { Icon } from "../../../shared/components/icon";

export interface Choice {
  id: string;
  label: string;
  /** What it leads to, in a few words, where the label alone could mislead. */
  note?: ReactNode;
  pick: () => void;
}

/** A few things it could be, each a click or its number; see
 * `AssistantWindow` for the keys. */
export function Choices({
  title,
  about,
  choices,
}: {
  title: string;
  about?: string;
  choices: Choice[];
}) {
  return (
    <section aria-live="polite">
      <h1 className="assistant__question">{title}</h1>
      {about && <p className="assistant__note">{about}</p>}
      <ul className="mt-3 space-y-2.5">
        {choices.map((choice) => (
          <li key={choice.id}>
            <button type="button" className="assistant__choice" onClick={choice.pick}>
              <span className="min-w-0 flex-1">
                <span className="assistant__choice-label">{choice.label}</span>
                {choice.note && <span className="assistant__choice-note">{choice.note}</span>}
              </span>
              <Icon name="chevronRight" className="size-4 shrink-0 text-accent-mark" />
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

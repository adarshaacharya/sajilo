import { useSettings } from "../../../shared/context/settings-context";
import { digits } from "../../../shared/lib/numerals";

export interface Choice {
  id: string;
  label: string;
  pick: () => void;
}

/** A few things it could be, each a click or its number; see
 * `AssistantWindow` for the keys. */
export function Choices({ title, choices }: { title: string; choices: Choice[] }) {
  const { numerals } = useSettings();
  return (
    <section aria-live="polite">
      <h1 className="assistant__title">{title}</h1>
      <ul className="mt-2.5 space-y-1.5">
        {choices.map((choice, index) => (
          <li key={choice.id}>
            <button type="button" className="assistant__choice" onClick={choice.pick}>
              <kbd className="assistant__key">{digits(index + 1, numerals)}</kbd>
              {choice.label}
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

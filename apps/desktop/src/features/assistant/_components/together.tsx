import { useSettings } from "../../../shared/context/settings-context";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import { clocksOf } from "../_lib/clocks";
import { isAnswered, pageOf, screenName } from "../_lib/screens";
import { AnswerTo } from "./answer-to";
import { WorldTimeAnswer } from "./answers";
import { Alone } from "./copy";

/** Several answers of one kind, "the time in Qatar and Japan", one under the
 * other in the order they were asked. */
export function Together({
  looks,
  onLook,
}: {
  looks: AssistantLook[];
  onLook: (look: AssistantLook) => void;
}) {
  return (
    <Alone value={false}>
      <div className="assistant__several">
        {looks.map((look) => (
          <Answer key={JSON.stringify(look)} look={look} onLook={onLook} />
        ))}
      </div>
    </Alone>
  );
}

function Answer({ look, onLook }: { look: AssistantLook; onLook: (look: AssistantLook) => void }) {
  const { t } = useSettings();
  if (look.kind === "worldTime") {
    const places = clocksOf(look.found);
    const only = places.length === 1 ? places[0] : undefined;
    if (only) return <WorldTimeAnswer place={only} among />;
  } else if (isAnswered(look)) return <AnswerTo look={look} />;
  // No clock, or several, by that name, or only a page has it: on its own.
  return (
    <button type="button" className="assistant__choice" onClick={() => onLook(look)}>
      {look.kind === "worldTime"
        ? t("assistant.time-in").replace("{place}", look.place)
        : t("assistant.open-the-page").replace("{screen}", screenName(pageOf(look), t))}
    </button>
  );
}

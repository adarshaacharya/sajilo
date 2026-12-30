import { type ReactNode, useContext, useEffect, useMemo } from "react";
import { useSettings } from "../../../shared/context/settings-context";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import { clocksOf } from "../_lib/clocks";
import { SHOWN, written } from "../_lib/found";
import { isAnswered, pageOf, screenName } from "../_lib/screens";
import { Tell, TellEach } from "../_lib/use-voice";
import { AnswerTo } from "./answer-to";
import { WorldTimeAnswer } from "./answers";
import { Alone } from "./copy";
import { CHOICE } from "./styles";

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
      <div className="flex flex-col gap-2.5">
        {looks.map((look, at) => (
          <TellAs key={JSON.stringify(look)} at={at}>
            <Answer look={look} onLook={onLook} />
          </TellAs>
        ))}
      </div>
    </Alone>
  );
}

/** Tells what the answer found under its own place among them. */
function TellAs({ at, children }: { at: number; children: ReactNode }) {
  const each = useContext(TellEach);
  const tell = useMemo(() => each && ((found: string) => each.found(at, found)), [each, at]);
  return <Tell value={tell}>{children}</Tell>;
}

function Answer({ look, onLook }: { look: AssistantLook; onLook: (look: AssistantLook) => void }) {
  if (look.kind === "worldTime") {
    const places = clocksOf(look.found);
    const only = places.length === 1 ? places[0] : undefined;
    if (only) return <WorldTimeAnswer place={only} among />;
  } else if (isAnswered(look)) return <AnswerTo look={look} />;
  // No clock, or several, by that name, or only a page has it: on its own.
  return <Elsewhere look={look} onLook={onLook} />;
}

function Elsewhere({
  look,
  onLook,
}: {
  look: AssistantLook;
  onLook: (look: AssistantLook) => void;
}) {
  const { t } = useSettings();
  const tell = useContext(Tell);
  useEffect(() => tell?.(written(SHOWN)), [tell]);
  return (
    <button type="button" className={CHOICE} onClick={() => onLook(look)}>
      {look.kind === "worldTime"
        ? t("assistant.time-in").replace("{place}", look.place)
        : t("assistant.open-the-page").replace("{screen}", screenName(pageOf(look), t))}
    </button>
  );
}

import { useSettings } from "../../../shared/context/settings-context";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import { clocksOf } from "../_lib/clocks";
import {
  DayAnswer,
  ElectricityAnswer,
  FestivalAnswer,
  InternetAnswer,
  WorldTimeAnswer,
} from "./answers";
import { PageButton } from "./page-button";

/** The page a kind of answer comes from; a day has one of its own. */
const PAGES: Partial<Record<AssistantLook["kind"], string>> = {
  worldTime: "/tools?tab=clock",
  festival: "/events",
  bill: "/bills",
};

/** Several answers of one kind, "the time in Qatar and Japan", one under the
 * other in the order they were asked. */
export function Together({
  looks,
  onLook,
}: {
  looks: AssistantLook[];
  onLook: (look: AssistantLook) => void;
}) {
  const kinds = new Set(looks.map((look) => look.kind));
  const page = looks[0] && kinds.size === 1 ? PAGES[looks[0].kind] : undefined;
  return (
    <>
      <div className="assistant__several">
        {looks.map((look) => (
          <Answer key={JSON.stringify(look)} look={look} onLook={onLook} />
        ))}
      </div>
      {page && <PageButton route={page} />}
    </>
  );
}

function Answer({ look, onLook }: { look: AssistantLook; onLook: (look: AssistantLook) => void }) {
  const { t } = useSettings();
  switch (look.kind) {
    case "worldTime": {
      const places = clocksOf(look.found);
      const only = places.length === 1 ? places[0] : undefined;
      if (only) return <WorldTimeAnswer place={only} bare />;
      // No clock, or several, by that name: asked on its own.
      return (
        <button type="button" className="assistant__more" onClick={() => onLook(look)}>
          {t("assistant.time-in").replace("{place}", look.place)}
        </button>
      );
    }
    case "day":
      return <DayAnswer date={look.date} bare />;
    case "festival":
      return <FestivalAnswer name={look.name} bare />;
    case "bill":
      return look.bill === "internet" ? <InternetAnswer bare /> : <ElectricityAnswer bare />;
    case "openScreen":
      return <PageButton route={look.route} />;
  }
}

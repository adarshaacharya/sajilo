import type { AssistantLook } from "../../../types/api/AssistantLook";
import { DayAnswer, ElectricityAnswer, FestivalAnswer, InternetAnswer } from "./answers";
import { NepseAnswer } from "./market-answer";
import { HolidayAnswer, PlansAnswer } from "./plans-answer";
import { ForexAnswer, FuelAnswer, MetalAnswer, ShareAnswer } from "./price-answer";
import { RashifalAnswer } from "./rashifal-answer";
import { WeatherAnswer } from "./weather-answer";

/** The answer to something Sajilo knows itself; see `isAnswered`. A clock is
 * shown by its own place, once it is known which one was meant. */
export function AnswerTo({ look }: { look: AssistantLook }) {
  switch (look.kind) {
    case "day":
      return <DayAnswer date={look.date} />;
    case "festival":
      return <FestivalAnswer name={look.name} />;
    case "bill":
      return look.bill === "internet" ? <InternetAnswer /> : <ElectricityAnswer />;
    case "nepse":
      return <NepseAnswer />;
    case "weather":
      return <WeatherAnswer look={look} />;
    case "share":
      return <ShareAnswer look={look} />;
    case "metal":
      return <MetalAnswer look={look} />;
    case "fuel":
      return <FuelAnswer look={look} />;
    case "forex":
      return <ForexAnswer look={look} />;
    case "rashifal":
      return <RashifalAnswer look={look} />;
    case "nextHoliday":
      return <HolidayAnswer />;
    case "plans":
      return <PlansAnswer date={look.date} />;
    default:
      return null;
  }
}

import type { AssistantLook } from "../../../types/api/AssistantLook";
import { DayAnswer, ElectricityAnswer, FestivalAnswer, InternetAnswer } from "./answers";
import { NepseAnswer } from "./market-answer";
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
    default:
      return null;
  }
}

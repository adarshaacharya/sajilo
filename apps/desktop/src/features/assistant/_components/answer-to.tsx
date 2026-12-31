import type { AssistantLook } from "../../../types/api/AssistantLook";
import { DayAnswer, ElectricityAnswer, FestivalAnswer, InternetAnswer } from "./answers";
import { ContactAnswer } from "./contact-answer";
import { NepseAnswer } from "./market-answer";
import { NewsAnswer } from "./news-answer";
import { NumbersAnswer } from "./number-card";
import { HolidayAnswer, PlansAnswer } from "./plans-answer";
import { ForexAnswer, FuelAnswer, MetalAnswer, ShareAnswer } from "./price-answer";
import { RashifalAnswer } from "./rashifal-answer";
import { AlreadyAnswer } from "./setting-card";
import { ConversionAnswer, InterestAnswer, VatAnswer } from "./sum-answer";
import { WaterAnswer } from "./water";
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
    case "contact":
      return <ContactAnswer look={look} />;
    case "numbers":
      return <NumbersAnswer found={look.found} />;
    case "news":
      return <NewsAnswer look={look} />;
    case "water":
      return <WaterAnswer />;
    case "already":
      return <AlreadyAnswer look={look} />;
    case "land":
    case "weight":
      return <ConversionAnswer look={look} />;
    case "vat":
      return <VatAnswer look={look} />;
    case "interest":
      return <InterestAnswer look={look} />;
    default:
      return null;
  }
}

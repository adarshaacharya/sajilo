import useSWR from "swr";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { catchAsFailed, loadedValue } from "../../../shared/lib/load-state";
import { digits } from "../../../shared/lib/numerals";
import { placeLabel, usePlaces } from "../../../shared/lib/places";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import type { NepaliDate } from "../../../types/api/NepaliDate";
import type { WeatherSnapshot } from "../../../types/api/WeatherSnapshot";
import { conditionTitle, hasPrecipitation } from "../../weather/_lib/format";
import { dayTitle, saidDay } from "../_lib/day-text";
import { type Found, NOT_REACHED, nothing } from "../_lib/found";
import { momentText } from "../_lib/moment-text";
import { spoken } from "../_lib/spoken";
import { useDays } from "../_lib/use-days";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { AnswerCard, Nothing } from "./answers";
import { Checking } from "./checking";

type Asked = Extract<AssistantLook, { kind: "weather" }>;

const WARMEST_HOUR = 14;

/** Whether the day's high is still to come: not said of one that has been. */
function canStillRise(weather: WeatherSnapshot): boolean {
  const hour = Number(
    new Date().toLocaleTimeString("en-GB", { hour: "2-digit", timeZone: "Asia/Kathmandu" }),
  );
  return hour < WARMEST_HOUR && weather.highCelsius >= weather.temperatureCelsius + 1;
}

/** The sky, the warmest and the coldest of a day; and how warm it is, for now. */
function readingOf(
  place: string,
  day: Pick<WeatherSnapshot, "condition" | "highCelsius" | "lowCelsius" | "precipitationChance">,
  now: WeatherSnapshot | false,
): Found {
  const degrees = (value: number) => `${Math.round(value)}°C`;
  return {
    place,
    weather: conditionTitle(day.condition, "en").toLowerCase(),
    now: now ? degrees(now.temperatureCelsius) : null,
    high: degrees(day.highCelsius),
    low: degrees(day.lowCelsius),
    rain_chance: `${Math.round(day.precipitationChance)}%`,
  };
}

/** A chance of rain worth a word when the sky alone doesn't say it. */
const LIKELY = 30;

/** The weather now, or on one of the days the forecast has. */
export function WeatherAnswer({ look }: { look: Asked }) {
  const { modules } = useSettings();
  const { asked, place, on } = look;
  if (asked && !place) return <NoPlace name={asked} />;
  return <Weather at={place?.id ?? modules.weatherLocation} on={on} />;
}

/** A place Sajilo has no weather for is said to be one, never answered with
 * another's. */
function NoPlace({ name }: { name: string }) {
  const { t } = useWords();
  useSaid(spoken.noWeatherThere, nothing("no weather for that place"));
  return (
    <Nothing about={t("screen.weather")} text={t("assistant.no-weather").replace("{name}", name)} />
  );
}

function Weather({ at, on }: { at: string; on: NepaliDate | null }) {
  const words = useWords();
  const { t, language, numerals } = words;
  const places = usePlaces();
  const { data, isValidating } = useSWR(`weather:${at}`, () =>
    catchAsFailed(api.getWeather(false, at)),
  );
  const found = useDays(on ? [on] : []);
  const day = found?.days[0];
  const loaded = loadedValue(data);
  // Never another place's reading under this one's name.
  const weather = loaded?.placeId === at ? loaded : undefined;
  const old = data?.status === "stale" || (isValidating && Boolean(weather));
  const forecast = day && weather?.daily.find((each) => each.date === day.gregorian);
  const known = weather && (on ? forecast : true);
  const place = placeLabel(places, at, language);
  const said = placeLabel(places, at, "ne");
  const rain = (chance: number, sky: Parameters<typeof hasPrecipitation>[0]) =>
    chance >= LIKELY && !hasPrecipitation(sky) ? chance : null;

  useSaid(
    isValidating || !data || places.length === 0 || (on && !found)
      ? null
      : !weather
        ? spoken.notReached
        : !on
          ? spoken.weatherNow(
              said,
              {
                degrees: weather.temperatureCelsius,
                high: canStillRise(weather) ? weather.highCelsius : null,
                sky: weather.condition,
              },
              old,
            )
          : forecast && found && day
            ? spoken.weatherOn(said, saidDay(day, found.todayIso), {
                high: forecast.highCelsius,
                low: forecast.lowCelsius,
                sky: forecast.condition,
                rain: rain(forecast.precipitationChance, forecast.condition),
              })
            : spoken.beyondForecast,
    !weather
      ? NOT_REACHED
      : known
        ? readingOf(placeLabel(places, at, "en"), forecast ?? weather, !on && weather)
        : nothing("the forecast doesn't reach that day"),
  );

  if (!data || (on && !found))
    return <Checking about={place} doing={t("assistant.doing-weather")} />;
  if (!weather) return <Nothing about={place} text={t("assistant.not-reached")} />;
  if (!known) return <Nothing about={place} text={t("assistant.beyond-forecast")} />;

  const degrees = (value: number) => `${digits(Math.round(value), numerals)}°`;
  const { highCelsius, lowCelsius, condition, precipitationChance } = forecast ?? weather;
  const chance = rain(precipitationChance, condition);
  const highAndLow = t("assistant.high-low")
    .replace("{high}", degrees(highCelsius))
    .replace("{low}", degrees(lowCelsius));
  return (
    <AnswerCard
      about={`${place} · ${found && day ? dayTitle(day, found.todayIso, words) : t("assistant.now")}`}
      answer={
        forecast
          ? `${degrees(highCelsius)} / ${degrees(lowCelsius)}`
          : degrees(weather.temperatureCelsius)
      }
      note={[
        conditionTitle(condition, language),
        !forecast && highAndLow,
        chance !== null &&
          t("weather.rain-chance").replace("{n}", `${digits(Math.round(chance), numerals)}%`),
        old &&
          t("assistant.last-known").replace("{time}", momentText(weather.observedAt, words).shown),
      ]
        .filter(Boolean)
        .join(" · ")}
    />
  );
}

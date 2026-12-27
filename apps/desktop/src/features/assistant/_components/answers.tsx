import { type ReactNode, useEffect, useState } from "react";
import { useSettings } from "../../../shared/context/settings-context";
import { api, type Conversion } from "../../../shared/lib/ipc";
import { digits } from "../../../shared/lib/numerals";
import { type ClockCity, minutesFromNepal, useWorldClocks } from "../../../shared/lib/world-clock";
import type { NepaliDate } from "../../../types/api/NepaliDate";
import { adText, bsText, weekdayText } from "../_lib/day-text";

/** Every answer has one shape: what it is, the answer itself, and a line
 * about it. `aside` is the free corner beside the first line. */
function AnswerCard({
  about,
  answer,
  note,
  aside,
}: {
  about: string;
  answer: string;
  note?: string;
  aside?: ReactNode;
}) {
  return (
    <section className="assistant__card" aria-live="polite">
      <div className="flex items-start justify-between gap-3">
        <p className="assistant__muted">{about}</p>
        {aside}
      </div>
      <p className="assistant__answer">{answer}</p>
      {note && <p className="assistant__note">{note}</p>}
    </section>
  );
}

export function WorldTimeAnswer({ place }: { place: ClockCity }) {
  const { t, numerals } = useSettings();
  const reading = useWorldClocks([place.timeZone])[place.timeZone];
  const apart = minutesFromNepal(place.timeZone);
  const hours = Math.floor(Math.abs(apart) / 60);
  const minutes = Math.abs(apart) % 60;
  const amount = [
    hours > 0 &&
      t(hours === 1 ? "assistant.hour" : "assistant.hours").replace("{n}", digits(hours, numerals)),
    minutes > 0 && t("assistant.minutes").replace("{n}", digits(minutes, numerals)),
  ]
    .filter(Boolean)
    .join(" ");
  const note =
    apart === 0
      ? t("assistant.same-as-nepal")
      : t(apart > 0 ? "assistant.ahead-of-nepal" : "assistant.behind-nepal").replace(
          "{time}",
          amount,
        );
  return (
    <AnswerCard
      about={t("assistant.time-in").replace("{place}", place.city)}
      answer={reading?.time ?? "…"}
      note={note}
    />
  );
}

export function DayAnswer({ date }: { date: NepaliDate }) {
  const settings = useSettings();
  const { t } = settings;
  const [day, setDay] = useState<Conversion | null>(null);
  const [tithi, setTithi] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const { year, month, day: dayOfMonth } = date;

  useEffect(() => {
    let live = true;
    setFailed(false);
    api
      .bsToAd(year, month, dayOfMonth)
      .then((found) => live && setDay(found))
      .catch(() => live && setFailed(true));
    // The date stands without its tithi, for a year the calendar has none for.
    api
      .eventsFor(year, month, dayOfMonth)
      .then((event) => live && setTithi(event?.tithi ?? null))
      .catch(() => live && setTithi(null));
    return () => {
      live = false;
    };
  }, [year, month, dayOfMonth]);

  if (failed) return <p className="assistant__title">{t("assistant.failed")}</p>;
  if (!day) return <AnswerCard about="…" answer="…" />;
  return (
    <AnswerCard
      about={weekdayText(day, settings)}
      answer={bsText(day, settings)}
      note={[adText(day), tithi].filter(Boolean).join(" · ")}
    />
  );
}

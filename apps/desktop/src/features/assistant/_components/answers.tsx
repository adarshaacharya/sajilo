import { type ReactNode, useEffect, useState } from "react";
import { StateBanner } from "../../../shared/components/state-banner";
import {
  api,
  type CalendarEvent,
  type Conversion,
  type FestivalAnswer as Festival,
} from "../../../shared/lib/ipc";
import { loadBanner, loadedValue } from "../../../shared/lib/load-state";
import { digits } from "../../../shared/lib/numerals";
import { relativeText } from "../../../shared/lib/relative-day";
import { minutesFromNepal, timeIn, useWorldClocks } from "../../../shared/lib/world-clock";
import type { InternetAccount } from "../../../types/api/InternetAccount";
import type { NepaliDate } from "../../../types/api/NepaliDate";
import type { WorldPlace } from "../../../types/api/WorldPlace";
import { daysText } from "../../bills/_components/internet";
import { dueLine, rupees, useElectricity } from "../../bills/electricity-due";
import { useInternet } from "../../bills/internet-due";
import {
  adText,
  bsText,
  dayNote,
  dayTitle,
  saidDay,
  timeTitle,
  weekdayText,
} from "../_lib/day-text";
import { foundDay, foundTime, nothing } from "../_lib/found";
import { spoken } from "../_lib/spoken";
import { useNepaliDay } from "../_lib/use-days";
import { useHolidayName } from "../_lib/use-holiday-name";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { Checking } from "./checking";
import { Alone, Copy } from "./copy";
import { ANSWER, TITLE } from "./styles";

/** Every answer has one shape: what it is, the answer itself, and a line
 * about it. */
export function AnswerCard({
  about,
  answer,
  copy = typeof answer === "string" ? answer : undefined,
  aside,
  note,
}: {
  about: string;
  answer: ReactNode;
  /** What is copied, where that isn't all of the answer. */
  copy?: string;
  /** A small picture of it, at the far end. */
  aside?: ReactNode;
  note?: string;
}) {
  return (
    <section aria-live="polite">
      <p className="text-text-secondary">{about}</p>
      <div className="flex items-end justify-between gap-4">
        <div className="flex min-w-0 items-center gap-2">
          <p className={ANSWER}>{answer}</p>
          {copy && <Copy text={copy} />}
        </div>
        {aside}
      </div>
      {note && <p className="text-text-muted in-data-example:truncate">{note}</p>}
    </section>
  );
}

export function WorldTimeAnswer({ place, among }: { place: WorldPlace; among?: boolean }) {
  const words = useWords();
  const { t, numerals, language } = words;
  const reading = useWorldClocks([place.timeZone])[place.timeZone];
  const apart = minutesFromNepal(place.timeZone);
  // Places have only their English names here, so one is named only when it has
  // to be told from another.
  const where = among ? `${place.name} मा` : apart === 0 ? "" : "त्यहाँ";
  const now = timeIn(place.timeZone);
  useSaid(spoken.time(now, where), { place: place.name, time: foundTime(now) });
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
      about={t("assistant.time-in").replace("{place}", place.name)}
      answer={language === "ne" ? timeTitle(now, words) : (reading?.time ?? "…")}
      note={note}
    />
  );
}

export function DayAnswer({ date }: { date: NepaliDate }) {
  const settings = useWords();
  const { t, language } = settings;
  const [day, setDay] = useState<Conversion | null>(null);
  /** The tithi in both languages; undefined until that is known. */
  const [tithi, setTithi] = useState<{ en: string; ne: string } | null>();
  /** What the calendar has for it; undefined until that is known. */
  const [event, setEvent] = useState<CalendarEvent | null>();
  const [todayIso, setTodayIso] = useState("");
  const [failed, setFailed] = useState(false);
  const { year, month, day: dayOfMonth } = date;

  useEffect(() => {
    let live = true;
    setFailed(false);
    Promise.all([api.bsToAd(year, month, dayOfMonth), api.today()])
      .then(([found, today]) => {
        if (!live) return;
        setTodayIso(today.gregorian);
        setDay(found);
        api
          .panchangaFor(found.gregorian)
          .then((panchanga) => live && setTithi(panchanga.almanac?.tithi ?? null))
          .catch(() => live && setTithi(null));
      })
      .catch(() => live && setFailed(true));
    // The date stands without its tithi, for a year the calendar has none for.
    api
      .eventsFor(year, month, dayOfMonth)
      .then((found) => live && setEvent(found))
      .catch(() => live && setEvent(null));
    return () => {
      live = false;
    };
  }, [year, month, dayOfMonth]);

  // A day off is what many ask about, so the answer says either way.
  const holiday = event ? event.is_public_holiday : null;
  const off = Boolean(holiday || day?.weeklyHoliday);
  const called = useHolidayName(holiday ? event?.name : null);
  const offText = off
    ? called
      ? t("assistant.a-holiday").replace("{name}", called)
      : t("assistant.day-off")
    : holiday === null
      ? null
      : t("assistant.no-day-off");
  useSaid(
    day && event !== undefined
      ? spoken.day(
          saidDay(day, todayIso),
          holiday && event?.name ? event.name : off || (holiday === null ? null : false),
        )
      : null,
    day
      ? {
          date: foundDay(day.nepali),
          english_date: day.gregorian,
          title: event?.name,
          day_off: off,
        }
      : undefined,
  );

  // The day's page takes it from the calendar, so this does too: the almanac
  // only puts the same one in English, for a window in English.
  const tithiText =
    language === "ne" || !event?.tithi
      ? event?.tithi
      : tithi === undefined
        ? null
        : tithi?.ne === event.tithi
          ? tithi.en
          : event.tithi;

  if (failed) return <p className={TITLE}>{t("assistant.failed")}</p>;
  if (!day) return <Checking doing={t("assistant.doing-calendar")} />;
  return (
    <AnswerCard
      about={weekdayText(day, settings)}
      answer={bsText(day, settings)}
      // On a festival its name matters more than the tithi, and in English
      // both wouldn't fit on a line.
      note={[adText(day), language === "ne" || !called ? tithiText : null, offText]
        .filter(Boolean)
        .join(" · ")}
    />
  );
}

/** When a festival is next, or plainly that the calendar doesn't say. */
export function FestivalAnswer({ name }: { name: string }) {
  const settings = useWords();
  const { t, language, numerals } = settings;
  const [found, setFound] = useState<Festival | null>(null);
  const [day, setDay] = useState<Conversion | null>(null);
  const [todayIso, setTodayIso] = useState("");
  const [failed, setFailed] = useState(false);

  useEffect(() => {
    let live = true;
    const load = async () => {
      const [festival, today] = await Promise.all([api.findFestival(name), api.today()]);
      const on = festival.status === "found" ? festival.date?.date : undefined;
      const conversion = on ? await api.bsToAd(on.year, on.month, on.day) : null;
      if (!live) return;
      setTodayIso(today.gregorian);
      setDay(conversion);
      setFound(festival);
    };
    setFound(null);
    setFailed(false);
    load().catch(() => live && setFailed(true));
    return () => {
      live = false;
    };
  }, [name]);

  const inNepali = found?.nameNe ?? found?.name ?? name;
  useSaid(
    !found
      ? null
      : day
        ? spoken.festival(inNepali, saidDay(day, todayIso))
        : found.status === "notPublished"
          ? spoken.festivalNotPublished(inNepali)
          : spoken.festivalUnknown,
    day && found
      ? { title: found.name, date: foundDay(day.nepali) }
      : nothing("the calendar has no date for it"),
  );

  if (failed) return <p className={TITLE}>{t("assistant.failed")}</p>;
  if (!found) return <Checking about={name} doing={t("assistant.doing-calendar")} />;
  const called = (language === "ne" && found.nameNe) || found.name;
  const away = found.date?.days_away ?? 0;
  return (
    <>
      {day ? (
        <AnswerCard
          about={called}
          answer={dayTitle(day, todayIso, settings)}
          note={[away > 1 && relativeText(away, t, numerals), dayNote(day, todayIso, settings)]
            .filter(Boolean)
            .join(" · ")}
        />
      ) : (
        <Nothing
          about={called}
          text={t(
            found.status === "notPublished"
              ? "assistant.festival-not-published"
              : "assistant.festival-unknown",
          )}
        />
      )}
    </>
  );
}

/** Said in the answer's place when there isn't one. */
export function Nothing({ about, text }: { about: string; text: string }) {
  return (
    <section aria-live="polite">
      <p className="text-text-secondary">{about}</p>
      <p className={TITLE}>{text}</p>
    </section>
  );
}

export function ElectricityAnswer() {
  const { t } = useWords();
  const { data } = useElectricity();
  const statement = loadedValue(data);
  const due = statement?.due;
  const lastDay = useNepaliDay(due?.until);
  useSaid(
    data?.status === "unavailable"
      ? spoken.noBill
      : due
        ? spoken.electricity(due.withRebate ?? due.total, due.daysLeft)
        : statement
          ? spoken.electricityPaid
          : null,
    due
      ? lastDay !== undefined
        ? {
            service: "electricity",
            amount: rupees(due.withRebate ?? due.total),
            due: lastDay && foundDay(lastDay),
          }
        : undefined
      : statement
        ? { service: "electricity", amount: "Rs 0", due: "nothing to pay" }
        : nothing("no account is saved"),
  );
  return (
    <>
      {data?.status === "unavailable" ? (
        <Nothing about={t("electricity.title")} text={t("assistant.no-bill")} />
      ) : (
        <StateBanner
          state={loadBanner(data)}
          skeleton={<Checking about={t("electricity.title")} doing={t("assistant.doing-bill")} />}
        >
          {due ? (
            <AnswerCard
              about={`${t("electricity.title")} · ${due.month}`}
              answer={rupees(due.withRebate ?? due.total)}
              note={dueLine(t, due)}
            />
          ) : (
            <AnswerCard
              about={t("electricity.title")}
              answer={t("electricity.all-paid")}
              note={
                statement?.paidUpto
                  ? t("electricity.paid-upto").replace("{month}", statement.paidUpto)
                  : undefined
              }
            />
          )}
        </StateBanner>
      )}
    </>
  );
}

export function InternetAnswer() {
  const { t } = useWords();
  const { data: accounts, error } = useInternet();
  useSaid(accounts?.length === 0 ? spoken.noBill : null, nothing("no account is saved"));
  return (
    <>
      {error ? (
        <StateBanner state={{ status: "failed", message: String(error) }} />
      ) : !accounts ? (
        <Checking about={t("internet.title")} doing={t("assistant.doing-bill")} />
      ) : accounts.length === 0 ? (
        <Nothing about={t("internet.title")} text={t("assistant.no-bill")} />
      ) : (
        <Alone value={accounts.length === 1}>
          <div className="flex flex-col gap-2.5">
            {accounts.map((account) => (
              <InternetAccountAnswer
                key={account.username}
                account={account}
                named={accounts.length > 1}
              />
            ))}
          </div>
        </Alone>
      )}
    </>
  );
}

function InternetAccountAnswer({ account, named }: { account: InternetAccount; named: boolean }) {
  const { t } = useWords();
  const status = loadedValue(account.state);
  const lastDay = useNepaliDay(status?.expiresOn);
  useSaid(
    status ? spoken.internet(status.disabled ? -1 : (status.daysLeft ?? 0)) : null,
    status && lastDay !== undefined
      ? {
          service: "internet",
          amount: status.renewalRate === null ? null : rupees(status.renewalRate),
          due: lastDay && foundDay(lastDay),
        }
      : undefined,
  );
  const about = named
    ? t("internet.title-named").replace("{name}", account.name)
    : t("internet.title");
  return (
    <StateBanner
      state={loadBanner(account.state)}
      skeleton={<Checking about={about} doing={t("assistant.doing-bill")} />}
    >
      {status && (
        <AnswerCard
          about={about}
          answer={daysText(t, status)}
          note={
            status.expiresLabel
              ? t("internet.runs-out").replace("{date}", status.expiresLabel)
              : status.package
          }
        />
      )}
    </StateBanner>
  );
}

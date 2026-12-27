import { useCallback, useEffect, useRef, useState } from "react";
import { CardTip, useCardTip } from "../../shared/components/card-tip";
import { Icon, type IconName } from "../../shared/components/icon";
import { useSettings } from "../../shared/context/settings-context";
import {
  api,
  type NotificationOptions,
  type ReminderCardView,
  type ReminderKind,
} from "../../shared/lib/ipc";
import { digits } from "../../shared/lib/numerals";
import { nextTarget, savePriceAlert, usePriceAlerts } from "../../shared/lib/price-alerts";
import { useFitWindow } from "../../shared/lib/use-fit-window";
import type { QuizDaily } from "../../types/api/QuizDaily";
import { useSentenceNumerals } from "../focus/_lib/format";
import { DailyQuestion } from "../games/daily-question";

const ICONS: Record<ReminderKind, IconName> = {
  plan: "calendar",
  festival: "festival",
  holiday: "holiday",
  ipo: "interest",
  sip: "banknote",
  keeper: "keeper",
  rashifal: "rashifal",
  announcement: "bell",
  quiz: "quiz",
  news: "news",
  priceAlert: "bell",
  note: "notes",
};

/** Where "Open" takes the popover for each kind of reminder. */
const ROUTES: Record<ReminderKind, string> = {
  plan: "/",
  festival: "/",
  holiday: "/",
  ipo: "/bazar",
  sip: "/bazar",
  keeper: "/keeper",
  rashifal: "/rashifal",
  announcement: "/",
  quiz: "/games?open=quiz",
  news: "/news",
  priceAlert: "/bazar",
  note: "/notes",
};

/** Keeper's kind is shared by the bills, the documents and share allotments,
 * so its cards say by their id which screen they belong to. */
function routeOf(reminder: ReminderCardView["reminder"]): string {
  // `sajilo.news.<each|daily>.<source>.<when>`: opens News on that source.
  if (reminder.kind === "news") {
    const source = reminder.id.split(".")[3];
    return source ? `/news?source=${encodeURIComponent(source)}` : ROUTES.news;
  }
  // `sajilo.alert.<stock|metal>.<symbol|metal>.<alert>.<when>`: opens it.
  if (reminder.kind === "priceAlert") {
    const [, , kind, what] = reminder.id.split(".");
    if (kind === "stock" && what) {
      return `/bazar?tab=stocks&view=nepse&symbol=${encodeURIComponent(what)}`;
    }
    return "/bazar?tab=metals";
  }
  // `sajilo.note.<note>.<reminder>`: opens that note.
  if (reminder.kind === "note") {
    const note = reminder.id.split(".")[2];
    return note ? `/notes?open=${encodeURIComponent(note)}` : ROUTES.note;
  }
  if (reminder.kind !== "keeper") return ROUTES[reminder.kind];
  if (reminder.id.startsWith("sajilo.boid.")) return "/bazar?tab=stocks&view=nepse&boid=1";
  // `sajilo.keeper.record.<document>.<due>.<days>`: opens that document.
  if (reminder.id.startsWith("sajilo.keeper.record.")) {
    const document = reminder.id.split(".")[3];
    return document ? `/keeper?open=${encodeURIComponent(document)}` : ROUTES.keeper;
  }
  return "/bills";
}

const KIND_LABELS = {
  plan: "reminder.kind.plan",
  festival: "reminder.kind.festival",
  holiday: "reminder.kind.holiday",
  ipo: "reminder.kind.ipo",
  sip: "reminder.kind.sip",
  keeper: "reminder.kind.keeper",
  rashifal: "reminder.kind.rashifal",
  announcement: "reminder.kind.announcement",
  quiz: "reminder.kind.quiz",
  news: "reminder.kind.news",
  priceAlert: "reminder.kind.price-alert",
  note: "reminder.kind.note",
} as const satisfies Record<ReminderKind, string>;

/** Festival and holiday titles are ours, so they follow the language; the
 * rest are the user's own words or a fund's name. */
const TRANSLATED_TITLES = {
  festival: "reminder.festival-tomorrow",
  holiday: "reminder.holiday-tomorrow",
} as const;

type CardSwitch = { option: keyof NotificationOptions; label: TurnOffLabel };
type TurnOffLabel = (typeof TURN_OFF_LABELS)[keyof typeof TURN_OFF_LABELS];

/** The Settings › Notifications switch behind each kind of card. */
const SWITCHES: Record<
  Exclude<ReminderKind, "announcement" | "news" | "priceAlert" | "note">,
  keyof NotificationOptions
> = {
  plan: "dayPlans",
  festival: "eveOfFestival",
  holiday: "eveOfPublicHoliday",
  ipo: "ipoClosingDay",
  sip: "sipPayment",
  keeper: "keeper",
  rashifal: "dailyRashifal",
  quiz: "dailyQuiz",
};

const TURN_OFF_LABELS = {
  plan: "reminder.off.plan",
  festival: "reminder.off.festival",
  holiday: "reminder.off.holiday",
  ipo: "reminder.off.ipo",
  sip: "reminder.off.sip",
  keeper: "reminder.off.keeper",
  rashifal: "reminder.off.rashifal",
  quiz: "reminder.off.quiz",
  notice: "reminder.off.notice",
  greeting: "reminder.off.greeting",
  update: "reminder.off.update",
  tip: "reminder.off.tip",
  ask: "reminder.off.ask",
} as const;

/** An announcement's switch follows its category, which its id carries:
 * `announcement:<category>:<id>`. Status and general notices have none. */
const ANNOUNCEMENT_SWITCHES: Record<string, keyof NotificationOptions> = {
  notice: "sajiloNotices",
  greeting: "sajiloGreetings",
  update: "sajiloUpdates",
  tip: "sajiloTips",
  ask: "sajiloAsks",
};

function switchFor(reminder: ReminderCardView["reminder"]): CardSwitch | null {
  // Following is per newsroom, undone from the News screen's bell.
  // A note's reminder is undone from the note itself.
  if (reminder.kind === "news" || reminder.kind === "priceAlert" || reminder.kind === "note")
    return null;
  if (reminder.kind === "announcement") {
    const category = reminder.id.split(":")[1] ?? "";
    const option = ANNOUNCEMENT_SWITCHES[category];
    return option
      ? { option, label: TURN_OFF_LABELS[category as keyof typeof TURN_OFF_LABELS] }
      : null;
  }
  return { option: SWITCHES[reminder.kind], label: TURN_OFF_LABELS[reminder.kind] };
}

/** Shell event: the reminder in front changed (dismissed, or an example). */
const CHANGED_EVENT = "sajilo://reminder-changed";
/** The calm cards, which may carry a tip; news, price alerts and the quiz are
 * about something now, and a tip there would read as an ad. */
const TIP_KINDS = new Set<ReminderKind>(["festival", "holiday", "plan", "keeper"]);

/** A card still waiting after this long shakes once more. */
const NUDGE_MS = 30_000;

/**
 * A festival, day plan, Keeper, IPO or SIP reminder as a card: the same small
 * unfocused window as a break, at the same spot, staying until it is dealt
 * with. Reminders that came due together follow each other in this card.
 */
export function ReminderCard() {
  const { t } = useSettings();
  const numerals = useSentenceNumerals();
  const [view, setView] = useState<ReminderCardView | null>(null);
  const [busy, setBusy] = useState(false);
  // The ⋯ choices replace the buttons in place: the card is its own small
  // window, sized to fit, so a dropdown would be cut off.
  const [options, setOptions] = useState(false);
  /** The other news on this card, opened under its headline. */
  const [stories, setStories] = useState(false);
  const [quizDone, setQuizDone] = useState(false);
  const tipKey =
    view && TIP_KINDS.has(view.reminder.kind) ? `${view.reminder.id}:${view.preview}` : null;
  const tip = useCardTip(tipKey, view?.preview ?? false);
  const markQuizDone = useCallback(() => setQuizDone(true), []);
  const [element, setElement] = useState<HTMLDivElement | null>(null);
  useFitWindow(element);

  const load = useCallback(() => {
    api
      .currentReminder()
      .then((next) => {
        setView(next);
        setBusy(false);
        setOptions(false);
      })
      .catch(() => {});
  }, []);

  useEffect(() => {
    load();
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void import("@tauri-apps/api/event")
      .then(({ listen }) => listen(CHANGED_EVENT, load))
      .then((stop) => {
        if (cancelled) stop();
        else unlisten = stop;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [load]);

  // Shakes as it arrives and once more if still waiting, like the break card.
  const [shakes, setShakes] = useState(0);
  const id = view?.reminder.id;
  // A new card has not been answered yet.
  useEffect(() => {
    if (id) setQuizDone(false);
  }, [id]);
  useEffect(() => {
    if (!id) return;
    const timer = window.setTimeout(() => setShakes((count) => count + 1), NUDGE_MS);
    return () => window.clearTimeout(timer);
  }, [id]);

  // A way out that needs no aim: Esc dismisses, as Skip would.
  const escRef = useRef<() => void>(() => {});
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !event.defaultPrevented) escRef.current();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  if (!view) return null;
  const { reminder } = view;
  const showTip = tip && !options && TIP_KINDS.has(reminder.kind);
  const also = view.also ?? [];
  const quiz = reminder.kind === "quiz";
  const titleKey =
    reminder.kind === "festival" || reminder.kind === "holiday"
      ? TRANSLATED_TITLES[reminder.kind]
      : null;

  // The reading is the point of this card, so its button says so; the
  // quiz's leads on to more questions.
  const openLabel =
    reminder.kind === "rashifal"
      ? "reminder.read"
      : reminder.kind === "quiz"
        ? "quiz.daily.more"
        : "reminder.open";

  /** Closes the card, opening the popover at `route` if given. */
  const close = (route: string | null) => {
    if (busy) return;
    setBusy(true);
    api.dismissReminder(route).catch(() => setBusy(false));
  };
  /** Opens what a reminder is about: its web page when it is about one (a
   * single story, in the browser), else its screen. Either way, done. */
  const openOf = (about: ReminderCardView["reminder"]) => {
    if (!about.link) return close(routeOf(about));
    void api.openExternalUrl(about.link).catch(() => {});
    close(null);
  };
  const dismiss = (open: boolean) => (open ? openOf(reminder) : close(null));
  escRef.current = () => close(null);
  const cardSwitch = switchFor(reminder);
  /** Switches this kind off, as Settings › Notifications would, and moves on. */
  const turnOff = async () => {
    if (busy || !cardSwitch) return;
    const { option } = cardSwitch;
    if (!view.preview) {
      const current = await api.getNotificationOptions().catch(() => null);
      if (current) {
        await api.setNotificationOptions({ ...current, [option]: false }).catch(() => {});
      }
    }
    close(null);
  };

  const moreButton = (
    <button
      type="button"
      onClick={() => setOptions((open) => !open)}
      aria-expanded={options}
      aria-label={t("reminder.options")}
      title={t("reminder.options")}
      className="reminder-card__more"
    >
      <Icon name="ellipsis" className="size-3.5" />
    </button>
  );

  return (
    <div
      key={`${reminder.id}.${shakes}`}
      ref={setElement}
      className={`break-card reminder-card--${reminder.kind}`}
      role="alert"
      data-tauri-drag-region
    >
      {quiz ? (
        // The question is the whole card: a slim header line, then the
        // question and its answers across the full width.
        <div className="space-y-2" data-tauri-drag-region>
          <div className="flex items-center gap-2" data-tauri-drag-region>
            <span className="reminder-card__badge" data-tauri-drag-region>
              <Icon name={ICONS.quiz} className="size-3.5" />
            </span>
            <p
              className="break-card__eyebrow reminder-card__heading min-w-0 flex-1"
              data-tauri-drag-region
            >
              {reminder.title}
              {view.preview && <span className="break-card__example">{t("break.example")}</span>}
            </p>
            {moreButton}
          </div>
          <CardQuestion fallback={reminder.body} onAnswered={markQuizDone} t={t} />
        </div>
      ) : (
        <div className="flex items-start gap-3" data-tauri-drag-region>
          <span className="break-card__icon" data-tauri-drag-region>
            <Icon name={ICONS[reminder.kind]} className="size-5" />
          </span>
          <div className="min-w-0 flex-1" data-tauri-drag-region>
            {/* A festival or holiday title already says what it is. */}
            {(!titleKey || view.preview) && (
              <p className="break-card__eyebrow" data-tauri-drag-region>
                {!titleKey && t(KIND_LABELS[reminder.kind])}
                {view.preview && <span className="break-card__example">{t("break.example")}</span>}
              </p>
            )}
            <p className="break-card__title" data-tauri-drag-region>
              {titleKey ? t(titleKey) : reminder.title}
            </p>
            {reminder.body && (
              <p className="break-card__body" data-tauri-drag-region>
                {reminder.body}
              </p>
            )}
            {stories && also.length > 0 && (
              <ul className="reminder-card__stories">
                {also.map((story) => (
                  <li key={story.id}>
                    <button type="button" onClick={() => openOf(story)} disabled={busy}>
                      <span className="reminder-card__story-source">{story.title}</span>
                      <span className="reminder-card__story-title">{story.body}</span>
                    </button>
                  </li>
                ))}
              </ul>
            )}
          </div>
          {moreButton}
        </div>
      )}

      {options ? (
        <div className="reminder-card__options">
          {cardSwitch && (
            <button type="button" onClick={() => void turnOff()} disabled={busy}>
              {t(cardSwitch.label)}
            </button>
          )}
          <button type="button" onClick={() => close("/settings/notifications")} disabled={busy}>
            {t("reminder.settings")}
          </button>
        </div>
      ) : (
        <div className="break-card__actions" data-tauri-drag-region>
          <span className="mr-auto flex min-w-0 items-center gap-1.5 text-[11px] text-text-muted">
            {also.length > 0 && (
              <button
                type="button"
                onClick={() => setStories((open) => !open)}
                aria-expanded={stories}
                className="reminder-card__expand"
              >
                {t("reminder.more-stories").replace("{n}", digits(also.length, numerals))}
                <Icon
                  name="chevronDown"
                  className={`size-2.5 transition-transform ${stories ? "rotate-180" : ""}`}
                />
              </button>
            )}
            {view.waiting > 0 && (
              <span data-tauri-drag-region>
                {t("reminder.more").replace("{n}", digits(view.waiting, numerals))}
              </span>
            )}
          </span>
          {quiz && !quizDone ? (
            // Unanswered, there is only one thing to do instead: not now.
            <button
              type="button"
              onClick={() => dismiss(false)}
              disabled={busy}
              className="break-card__button break-card__button--quiet"
            >
              {t("quiz.daily.skip")}
            </button>
          ) : (
            <>
              {reminder.kind === "priceAlert" && !view.preview && (
                <AgainAt id={reminder.id} onDone={() => dismiss(false)} disabled={busy} />
              )}
              <button
                type="button"
                onClick={() => dismiss(true)}
                disabled={busy}
                className="break-card__button break-card__button--quiet"
              >
                {t(openLabel)}
              </button>
              <button
                type="button"
                onClick={() => dismiss(false)}
                disabled={busy}
                className="break-card__button break-card__button--main"
              >
                {t(quiz ? "quiz.daily.done" : "reminder.dismiss")}
              </button>
            </>
          )}
        </div>
      )}
      {showTip && <CardTip tip={tip} />}
    </div>
  );
}

/** One tap to watch for the next level: the same way, 5% further on. */
function AgainAt({ id, onDone, disabled }: { id: string; onDone: () => void; disabled: boolean }) {
  const { t } = useSettings();
  const alerts = usePriceAlerts();
  const alertId = id.split(".")[4];
  const alert = alerts.find((each) => each.id === alertId);
  if (!alert || alert.active) return null;
  const next = nextTarget(alert.price, alert.direction);
  return (
    <button
      type="button"
      disabled={disabled}
      onClick={() =>
        void savePriceAlert({
          id: alert.id,
          item: alert.item,
          direction: alert.direction,
          price: next,
        })
          .then(onDone)
          .catch(() => {})
      }
      className="break-card__button break-card__button--quiet"
    >
      {t("alerts.again-at").replace("{price}", new Intl.NumberFormat("en-IN").format(next))}
    </button>
  );
}

/** The question of the day, answered on the card itself. The question
 * text stands alone if the quiz can't be read. */
function CardQuestion({
  fallback,
  onAnswered,
  t,
}: {
  fallback: string;
  onAnswered: () => void;
  t: ReturnType<typeof useSettings>["t"];
}) {
  const [daily, setDaily] = useState<QuizDaily | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    api
      .quizDaily()
      .then((today) => {
        setDaily(today);
        if (today?.chosen != null) onAnswered();
      })
      .catch(() => {});
  }, [onAnswered]);
  if (!daily) {
    return <p className="break-card__body">{fallback}</p>;
  }
  return (
    <div>
      <DailyQuestion
        daily={daily}
        busy={busy}
        onAnswer={(place) => {
          setBusy(true);
          api
            .quizDailyAnswer(place)
            .then((next) => {
              setDaily(next);
              onAnswered();
            })
            .catch(() => {})
            .finally(() => setBusy(false));
        }}
        t={t}
      />
    </div>
  );
}

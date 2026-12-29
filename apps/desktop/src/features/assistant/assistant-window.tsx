import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "../../shared/components/icon";
import { useSettings } from "../../shared/context/settings-context";
import { useAssistant } from "../../shared/lib/assistant";
import { api } from "../../shared/lib/ipc";
import { LIMITS } from "../../shared/lib/limits";
import { announcePlansChanged } from "../../shared/lib/plans-changed";
import type { AssistantAction } from "../../types/api/AssistantAction";
import type { AssistantBill } from "../../types/api/AssistantBill";
import type { AssistantChange } from "../../types/api/AssistantChange";
import type { AssistantLook } from "../../types/api/AssistantLook";
import type { NepaliDate } from "../../types/api/NepaliDate";
import type { WorldPlace } from "../../types/api/WorldPlace";
import {
  DayAnswer,
  ElectricityAnswer,
  FestivalAnswer,
  InternetAnswer,
  WorldTimeAnswer,
} from "./_components/answers";
import { ChangeCard, type Done } from "./_components/change-card";
import { type Choice, Choices } from "./_components/choices";
import { Listening, MOMENTS } from "./_components/listening";
import { PlanWhen } from "./_components/move-card";
import { openPage, PageButton } from "./_components/page-button";
import { Together } from "./_components/together";
import { clocksOf } from "./_lib/clocks";
import { screenName } from "./_lib/screens";
import { spoken } from "./_lib/spoken";
import { useFitHeight } from "./_lib/use-fit-height";
import { Say, useVoice } from "./_lib/use-voice";

/** Sent each time the window is brought up again, with whether to listen;
 * see `commands::assistant::show`. */
const SHOWN = "sajilo://assistant-shown";
/** Long enough to read what was done and reach Undo. */
const DONE_MS = 8000;

type Step =
  | { kind: "typing" }
  | { kind: "listening" }
  | { kind: "working" }
  | { kind: "time"; place: WorldPlace }
  | { kind: "day"; date: NepaliDate }
  | { kind: "festival"; name: string }
  | { kind: "bill"; bill: AssistantBill }
  | { kind: "chooseBill" }
  | { kind: "together"; looks: AssistantLook[] }
  | { kind: "change"; change: AssistantChange }
  | { kind: "done"; done: Done }
  | { kind: "undone"; text: string }
  | { kind: "noPlan"; title: string }
  | { kind: "choose"; actions: AssistantAction[] }
  | { kind: "choosePlace"; places: WorldPlace[] }
  | { kind: "unknownPlace"; name: string }
  | { kind: "several" }
  | { kind: "help" }
  | { kind: "unclear" }
  | { kind: "beyond" }
  | { kind: "silent" }
  | { kind: "failed" };

/** Where nothing is asked back, the text box stands under what came of the
 * request, ready for the next one. */
const NEXT: ReadonlySet<Step["kind"]> = new Set([
  "time",
  "day",
  "festival",
  "bill",
  "together",
  "done",
  "undone",
  "noPlan",
  "several",
  "help",
  "unclear",
  "beyond",
  "silent",
  "failed",
]);

/** What is said aloud at a step that has nothing of its own to say; answers
 * and cards say themselves. */
const LINES: Partial<Record<Step["kind"], string>> = {
  choose: spoken.which,
  choosePlace: spoken.whichPlace,
  chooseBill: spoken.whichBill,
  unknownPlace: spoken.unknownPlace,
  noPlan: spoken.noPlan,
  several: spoken.several,
  help: spoken.help,
  unclear: spoken.unclear,
  beyond: spoken.beyond,
  failed: spoken.failed,
};

interface Request {
  text: string;
  spoken: boolean;
}

/**
 * The assistant: one request over whatever app is in front, typed or spoken,
 * and what came of it, all in this one window.
 *
 * What was asked always stays on top, one click from being corrected.
 * Questions are answered at once, with a way to the page the answer is from;
 * anything that would change what is saved waits on a card for a yes.
 * Typing works at every step: the text box keeps the keyboard even while it
 * is out of sight. Under an answer it is in sight, for the next question.
 * What was asked aloud is also answered aloud; what was typed never is.
 */
export function AssistantWindow() {
  const { t } = useSettings();
  const info = useAssistant();
  const [step, setStep] = useState<Step>({ kind: "typing" });
  const [request, setRequest] = useState<Request | null>(null);
  const [text, setText] = useState("");
  /** A plan that was to be changed and isn't there, above what the request
   * comes to without it. */
  const [missing, setMissing] = useState<string | null>(null);
  /** The latest moments of the voice; none until the microphone hears. */
  const [loudness, setLoudness] = useState<readonly number[]>([]);
  const { speaking, say, hush } = useVoice();
  const [root, setRoot] = useState<HTMLElement | null>(null);
  const box = useRef<HTMLInputElement>(null);
  // Every new request, and closing, makes an answer still on its way stale.
  const turn = useRef(0);
  useFitHeight(root);

  const look = useCallback((look: AssistantLook) => {
    switch (look.kind) {
      case "worldTime": {
        const places = clocksOf(look.found);
        const only = places.length === 1 ? places[0] : undefined;
        if (only) setStep({ kind: "time", place: only });
        else if (places.length > 1) setStep({ kind: "choosePlace", places });
        else setStep({ kind: "unknownPlace", name: look.place });
        return;
      }
      case "day":
        return setStep({ kind: "day", date: look.date });
      case "festival":
        return setStep({ kind: "festival", name: look.name });
      case "bill":
        return setStep(look.bill ? { kind: "bill", bill: look.bill } : { kind: "chooseBill" });
      case "openScreen":
        return openPage(look.route);
    }
  }, []);

  /** Shows what was asked for, or the card a change waits on. Nothing here
   * can make the change: that is the card's, after a yes. */
  const act = useCallback(
    (action: AssistantAction) => {
      if (action.kind === "change") setStep({ kind: "change", change: action.change });
      else look(action.look);
    },
    [look],
  );

  const ask = useCallback(
    async (asked: Request) => {
      if (!asked.text.trim()) return;
      const mine = ++turn.current;
      hush();
      setRequest({ ...asked, text: asked.text.trim() });
      setText("");
      setMissing(null);
      setStep({ kind: "working" });
      try {
        const reply = await api.assistantAsk(asked.text);
        if (mine !== turn.current) return;
        if (reply.kind === "act") {
          setMissing(reply.missing);
          act(reply.action);
        } else if (reply.kind === "unsure") setStep({ kind: "choose", actions: reply.choices });
        else setStep(reply);
      } catch {
        if (mine === turn.current) setStep({ kind: "failed" });
      }
    },
    [act, hush],
  );

  const listen = useCallback(async () => {
    const mine = ++turn.current;
    // Or it would hear itself.
    hush();
    setRequest(null);
    setText("");
    setLoudness([]);
    setStep({ kind: "listening" });
    try {
      const heard = await api.assistantListen((now) => {
        if (mine !== turn.current) return;
        if (now.kind === "closed") setStep({ kind: "working" });
        else setLoudness((before) => [...before.slice(1 - MOMENTS), now.loudness]);
      });
      if (mine !== turn.current) return;
      if (heard.kind === "words") void ask({ text: heard.text, spoken: true });
      else if (heard.kind === "nothing") setStep({ kind: "silent" });
    } catch {
      if (mine === turn.current) setStep({ kind: "failed" });
    }
  }, [ask, hush]);

  /** What was said is all there is: no waiting for the pause after it. */
  const send = () => {
    if (loudness.length === 0) return;
    setStep({ kind: "working" });
    void api.assistantListenEnd(true).catch(() => {});
  };

  /** Back to the text box, empty or holding what was asked to be corrected. */
  const type = useCallback(
    (start = "") => {
      turn.current += 1;
      hush();
      void api.assistantListenEnd(false).catch(() => {});
      setRequest(null);
      setText(start);
      setStep({ kind: "typing" });
    },
    [hush],
  );

  const close = useCallback(() => {
    turn.current += 1;
    hush();
    void api.assistantHide().catch(() => {});
  }, [hush]);

  // Clicking away closes the window, and a voice from nowhere is unwelcome.
  useEffect(() => {
    window.addEventListener("blur", hush);
    return () => window.removeEventListener("blur", hush);
  }, [hush]);

  // Opened, now or again: by the shortcut to listen, by the button to type.
  useEffect(() => {
    const open = (listening: boolean) => {
      if (listening) void listen();
      else type();
      window.setTimeout(() => box.current?.focus(), 0);
    };
    open(new URLSearchParams(window.location.search).has("listen"));
    let stop: (() => void) | undefined;
    let live = true;
    import("@tauri-apps/api/event")
      .then(({ listen: on }) => on<boolean>(SHOWN, (event) => open(event.payload)))
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      })
      .catch(() => {});
    return () => {
      live = false;
      stop?.();
    };
  }, [listen, type]);

  // The keyboard belongs to the text box, except where the step has a button
  // or a field that takes Enter.
  useEffect(() => {
    if (step.kind !== "change" && step.kind !== "unknownPlace") box.current?.focus();
  }, [step]);

  const aloud = Boolean(info?.speaks && request?.spoken);
  useEffect(() => {
    const line = LINES[step.kind];
    if (aloud && line) say(line);
  }, [step, aloud, say]);

  // Whoever has begun on the next one isn't done here.
  const begun = text !== "";
  useEffect(() => {
    if (begun || (step.kind !== "done" && step.kind !== "undone")) return;
    const timer = window.setTimeout(close, step.kind === "done" ? DONE_MS : 1500);
    return () => window.clearTimeout(timer);
  }, [step, begun, close]);

  const choices: Choice[] = choicesFor(step).map((choice) => ({
    ...choice,
    pick: () => {
      hush();
      choice.pick();
    },
  }));

  const onKeyDown = (event: React.KeyboardEvent) => {
    // A key that confirms a word in a Nepali input method isn't ours.
    if (event.nativeEvent.isComposing || event.defaultPrevented) return;
    if (event.key === "Escape") {
      event.preventDefault();
      if (step.kind === "listening") type();
      else close();
      return;
    }
    // 1, 2, 3 or १, २, ३, whichever the keyboard types.
    const picked =
      choices[Number(event.key.replace(/[०-९]/, (d) => "०१२३४५६७८९".indexOf(d).toString())) - 1];
    if (picked && !text) {
      event.preventDefault();
      picked.pick();
    }
  };

  const typing = step.kind === "typing";
  const next = NEXT.has(step.kind);
  const inSight = typing || next;
  const again = info?.hears ? (
    <button type="button" className="assistant__btn" onClick={() => void listen()}>
      <Icon name="mic" className="size-3.5" />
      {t("assistant.say-again")}
    </button>
  ) : null;

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: keys for the whole window
    <div className="assistant" onKeyDown={onKeyDown}>
      <div className="assistant__page" ref={setRoot} data-tauri-drag-region>
        {!typing && request && (
          <div className="assistant__asked">
            <button
              type="button"
              className="assistant__asked-words"
              onClick={() => type(request.text)}
              title={t("assistant.fix")}
            >
              <Icon
                name={request.spoken ? "mic" : "keyboard"}
                className="size-4 shrink-0 text-accent-mark"
              />
              <span className="assistant__asked-text">{request.text}</span>
              <span className="assistant__fix">
                <Icon name="pencil" className="size-3.5" />
                {t("assistant.fix")}
              </span>
            </button>
            {speaking && (
              <button
                type="button"
                className="assistant__hush"
                onClick={hush}
                title={t("assistant.stop-voice")}
              >
                <Icon name="stop" className="size-2.5" />
                {t("assistant.stop-voice")}
              </button>
            )}
          </div>
        )}

        <form
          className={
            inSight ? `field-shell assistant__box${next ? " assistant__box--next" : ""}` : "sr-only"
          }
          onSubmit={(event) => {
            event.preventDefault();
            if (step.kind === "listening") send();
            else void ask({ text, spoken: false });
          }}
        >
          <Icon name="ask" className="size-5 shrink-0 text-accent-mark" />
          <input
            ref={box}
            type="text"
            value={text}
            maxLength={LIMITS.ASK}
            onChange={(event) => {
              const value = event.target.value;
              if (!inSight) return type(value);
              // The answer stays to be read while the next one is typed.
              hush();
              setText(value);
            }}
            placeholder={t(next ? "assistant.next" : "assistant.placeholder")}
            aria-label={t("assistant.placeholder")}
            className="assistant__input"
          />
          {inSight && text.trim() && (
            <button
              type="submit"
              className="assistant__send"
              aria-label={t("assistant.send")}
              title={t("assistant.send")}
            >
              <Icon name="send" className="size-4" />
            </button>
          )}
          {inSight && !text.trim() && info?.hears && (
            <button type="button" className="assistant__mic" onClick={() => void listen()}>
              <Icon name="mic" className="size-4" />
              {t("assistant.speak")}
            </button>
          )}
        </form>

        {missing && (step.kind === "change" || isAnswer(step)) && (
          <p className="assistant__muted">{t("assistant.no-plan").replace("{title}", missing)}</p>
        )}

        <Say value={aloud ? say : null}>{body()}</Say>

        {info?.standIn && <p className="assistant__stand-in">{t("assistant.stand-in")}</p>}
      </div>
    </div>
  );

  function choicesFor(now: Step): Choice[] {
    switch (now.kind) {
      case "choose": {
        const actions = now.actions.map((action, index) => ({
          id: String(index),
          ...actionText(action, t),
          pick: () => act(action),
        }));
        // Two close meanings are the whole question; "Fix" above is the way
        // out. Unrelated ones may all be wrong.
        if (isPageOrBill(now.actions)) return actions;
        const other = () => type(request?.text);
        return [...actions, { id: "other", label: t("assistant.something-else"), pick: other }];
      }
      case "choosePlace":
        return now.places.map((place) => ({
          id: place.timeZone,
          label: place.name,
          note: place.country,
          pick: () => setStep({ kind: "time", place }),
        }));
      case "chooseBill":
        return [
          {
            id: "electricity",
            label: t("electricity.title"),
            pick: () => setStep({ kind: "bill", bill: "electricity" }),
          },
          {
            id: "internet",
            label: t("internet.title"),
            pick: () => setStep({ kind: "bill", bill: "internet" }),
          },
          {
            id: "other",
            label: t("assistant.another-bill"),
            note: t("assistant.another-bill-note"),
            pick: () => openPage("/bills"),
          },
        ];
      default:
        return [];
    }
  }

  function body(): ReactNode {
    switch (step.kind) {
      case "typing":
        return <Examples onPick={(example) => void ask({ text: example, spoken: false })} />;
      case "listening":
        return <Listening loudness={loudness} onSend={send} onCancel={() => type()} />;
      case "working":
        return (
          <p className="assistant__muted assistant__working" role="status">
            {t("assistant.working")}
          </p>
        );
      case "time":
        return <WorldTimeAnswer place={step.place} />;
      case "day":
        return <DayAnswer date={step.date} />;
      case "festival":
        return <FestivalAnswer name={step.name} />;
      case "bill":
        return step.bill === "electricity" ? <ElectricityAnswer /> : <InternetAnswer />;
      case "together":
        return <Together looks={step.looks} onLook={look} />;
      case "chooseBill":
        return <Choices title={t("assistant.which-bill")} choices={choices} />;
      case "change":
        return (
          <ChangeCard
            change={step.change}
            onCancel={close}
            onDone={(done) => {
              hush();
              setStep({ kind: "done", done });
              if (aloud) say(done.said);
            }}
          />
        );
      case "done":
        return (
          <div className="assistant__saved" role="status">
            <Icon name="checkmark" className="size-5 shrink-0 text-positive" />
            <span className="min-w-0 flex-1">
              <span className="assistant__choice-label">{step.done.title}</span>
              <span className="assistant__choice-note truncate">{step.done.about}</span>
            </span>
            <button
              type="button"
              className="assistant__btn"
              onClick={() =>
                api
                  .assistantUndo()
                  .then(() => {
                    void announcePlansChanged();
                    setStep({ kind: "undone", text: step.done.undone });
                  })
                  .catch(() => setStep({ kind: "failed" }))
              }
            >
              {t("notes.undo")}
            </button>
          </div>
        );
      case "undone":
        return (
          <p className="assistant__saved" role="status">
            {step.text}
          </p>
        );
      case "noPlan":
        return (
          <>
            <section aria-live="polite">
              <h1 className="assistant__title">
                {t("assistant.no-plan").replace("{title}", step.title)}
              </h1>
              <p className="assistant__muted mt-1">{t("assistant.no-plan-hint")}</p>
            </section>
            <PageButton route="/events" />
          </>
        );
      case "choose":
        return (
          <Choices
            title={t(isPageOrBill(step.actions) ? "assistant.page-or-bill" : "assistant.which")}
            choices={choices}
          />
        );
      case "choosePlace":
        return <Choices title={t("assistant.which-place")} choices={choices} />;
      case "unknownPlace":
        return (
          <UnknownPlace
            key={step.name}
            name={step.name}
            onName={(place) =>
              void api
                .worldPlaces(place)
                .then((found) => look({ kind: "worldTime", place, found }))
                .catch(() => setStep({ kind: "failed" }))
            }
            again={again}
          />
        );
      case "several":
        return (
          <section aria-live="polite">
            <h1 className="assistant__title">{t("assistant.several")}</h1>
            <p className="assistant__muted mt-1">{t("assistant.several-hint")}</p>
          </section>
        );
      case "help":
        return (
          <section aria-live="polite">
            <h1 className="assistant__title mb-2.5">{t("assistant.can-ask")}</h1>
            <Examples onPick={(example) => void ask({ text: example, spoken: false })} />
          </section>
        );
      case "unclear":
        return (
          <section aria-live="polite">
            <h1 className="assistant__title">{t("assistant.unclear")}</h1>
            <p className="assistant__muted mt-1 mb-2.5">{t("assistant.unclear-hint")}</p>
            <Examples onPick={(example) => void ask({ text: example, spoken: false })} />
          </section>
        );
      case "beyond":
        return (
          <section aria-live="polite">
            <h1 className="assistant__title">{t("assistant.beyond")}</h1>
            <p className="assistant__muted mt-1 mb-2.5">{t("assistant.beyond-hint")}</p>
            <Examples onPick={(example) => void ask({ text: example, spoken: false })} />
          </section>
        );
      case "silent":
        return (
          <section aria-live="polite">
            <h1 className="assistant__title">{t("assistant.silent")}</h1>
            <p className="assistant__muted mt-1">{t("assistant.silent-hint")}</p>
          </section>
        );
      case "failed":
        return (
          <section role="alert">
            <h1 className="assistant__title">{t("assistant.failed")}</h1>
            <button
              type="button"
              className="assistant__btn mt-2.5"
              onClick={() => (request ? void ask(request) : type())}
            >
              {t("assistant.try-again")}
            </button>
          </section>
        );
    }
  }
}

/** A step that shows an answer, rather than asking or reporting something. */
function isAnswer(step: Step): boolean {
  return ["time", "day", "festival", "bill", "together"].includes(step.kind);
}

/** The Bills page or one bill: the pair that is hardest to tell apart. */
function isPageOrBill(actions: readonly AssistantAction[]): boolean {
  const looks = actions.flatMap((action) => (action.kind === "look" ? [action.look] : []));
  return (
    actions.length === 2 &&
    looks.some((look) => look.kind === "openScreen" && look.route === "/bills") &&
    looks.some((look) => look.kind === "bill" && !look.bill)
  );
}

function actionText(
  action: AssistantAction,
  t: ReturnType<typeof useSettings>["t"],
): Pick<Choice, "label" | "note"> {
  if (action.kind === "change") {
    const { change } = action;
    return change.kind === "savePlan"
      ? { label: t("assistant.save-as-plan").replace("{title}", change.plan.title) }
      : {
          label: t("assistant.move").replace("{title}", change.moving.title),
          note: <PlanWhen moving={change.moving} />,
        };
  }
  const { look } = action;
  switch (look.kind) {
    case "worldTime":
      return { label: t("assistant.time-in").replace("{place}", look.place) };
    case "day":
      return { label: t("screen.date-details") };
    case "festival":
      return { label: look.name };
    case "bill":
      return look.bill
        ? { label: t(look.bill === "electricity" ? "electricity.title" : "internet.title") }
        : { label: t("assistant.find-bill"), note: t("assistant.find-bill-note") };
    case "openScreen":
      return {
        label: t("assistant.open-the-page").replace("{screen}", screenName(look.route, t)),
        note: look.route === "/bills" ? t("assistant.all-bills") : undefined,
      };
  }
}

/** Things to ask, for a first look at an empty box. */
function Examples({ onPick }: { onPick: (example: string) => void }) {
  const { t } = useSettings();
  const examples = [
    t("assistant.example-time"),
    t("assistant.example-plan"),
    t("assistant.example-day"),
  ];
  return (
    <div className="flex flex-wrap gap-1.5">
      {examples.map((example) => (
        <button
          type="button"
          key={example}
          className="assistant__example"
          onClick={() => onPick(example)}
        >
          {example}
        </button>
      ))}
    </div>
  );
}

/** No clock is kept for that name: said plainly, and asked again, never
 * answered with somewhere else. */
function UnknownPlace({
  name,
  onName,
  again,
}: {
  name: string;
  onName: (name: string) => void;
  again: ReactNode;
}) {
  const { t } = useSettings();
  const [right, setRight] = useState(name);
  return (
    <form
      aria-live="polite"
      onSubmit={(event) => {
        event.preventDefault();
        if (right.trim()) onName(right);
      }}
    >
      <h1 className="assistant__title">{t("assistant.unknown-place").replace("{name}", name)}</h1>
      <p className="assistant__muted mt-1">{t("assistant.unknown-place-hint")}</p>
      <input
        type="text"
        value={right}
        maxLength={LIMITS.SEARCH}
        // biome-ignore lint/a11y/noAutofocus: this is what the window is asking
        autoFocus
        onFocus={(event) => event.target.select()}
        onChange={(event) => setRight(event.target.value)}
        aria-label={t("assistant.unknown-place-hint")}
        className="assistant__name"
      />
      <div className="mt-2.5 flex gap-2">
        <button
          type="submit"
          disabled={!right.trim()}
          className="assistant__btn assistant__btn--main"
        >
          {t("assistant.use-name")}
        </button>
        {again}
      </div>
    </form>
  );
}

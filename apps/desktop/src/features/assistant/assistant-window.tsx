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
import { useDrag } from "./_lib/use-drag";
import { useFitHeight } from "./_lib/use-fit-height";
import { Say, useVoice } from "./_lib/use-voice";

/** Sent each time the window is brought up again, with whether to listen;
 * see `commands::assistant::show`. */
const SHOWN = "sajilo://assistant-shown";
const HIDDEN = "sajilo://assistant-hidden";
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
  | { kind: "perhaps"; page: AssistantLook }
  | { kind: "choosePlace"; places: WorldPlace[] }
  | { kind: "unknownPlace"; name: string }
  | { kind: "several" }
  | { kind: "help" }
  | { kind: "unclear" }
  | { kind: "beyond" }
  | { kind: "silent" }
  | { kind: "failed" };

/** What is said aloud at a step that has nothing of its own to say; answers
 * and cards say themselves. */
const LINES: Partial<Record<Step["kind"], string>> = {
  choose: spoken.which,
  perhaps: spoken.perhaps,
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
 * The assistant: one slim bar over whatever app is in front, for a request
 * typed or spoken. The window is only ever taller for what came of it.
 *
 * What was asked, or heard, stays in the bar and is selected: typing writes
 * the next request over it, and a click puts a wrong word right. Questions
 * are answered at once, with a way to the page the answer is from; anything
 * that would change what is saved waits on a card for a yes. What was asked
 * aloud is also answered aloud; what was typed never is.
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
  /** What was asked wasn't made out, and the answer is to a guess at it. */
  const [guessed, setGuessed] = useState(false);
  /** The latest moments of the voice; none until the microphone hears. */
  const [loudness, setLoudness] = useState<readonly number[]>([]);
  /** Things to ask, when that was asked for. */
  const [examples, setExamples] = useState(false);
  const { speaking, say, hush } = useVoice();
  const [root, setRoot] = useState<HTMLElement | null>(null);
  const box = useRef<HTMLInputElement>(null);
  const drag = useDrag();
  // Every new request, and closing, makes an answer still on its way stale.
  const turn = useRef(0);
  // A double click on Save would land its second click below a window that
  // shrank at once, which counts as clicking away and takes Undo with it.
  const up = useFitHeight(root, step.kind === "done" || step.kind === "undone");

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
      setExamples(false);
      setRequest({ ...asked, text: asked.text.trim() });
      setText(asked.text.trim());
      setMissing(null);
      setGuessed(false);
      setStep({ kind: "working" });
      try {
        const reply = await api.assistantAsk(asked.text);
        if (mine !== turn.current) return;
        if (reply.kind === "act") {
          setMissing(reply.missing);
          act(reply.action);
        } else if (reply.kind === "perhaps") {
          setGuessed(true);
          // A page would take the place of whatever is on the screen.
          if (reply.look.kind === "openScreen") setStep({ kind: "perhaps", page: reply.look });
          else look(reply.look);
        } else if (reply.kind === "unsure") setStep({ kind: "choose", actions: reply.choices });
        else setStep(reply);
      } catch {
        if (mine === turn.current) setStep({ kind: "failed" });
      }
    },
    [act, look, hush],
  );

  const listen = useCallback(async () => {
    const mine = ++turn.current;
    // Or it would hear itself.
    hush();
    setExamples(false);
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

  /** Back to the bar alone, empty or holding what was asked to be corrected. */
  const type = useCallback(
    (start = "") => {
      turn.current += 1;
      hush();
      void api.assistantListenEnd(false).catch(() => {});
      setExamples(false);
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
      .then(({ listen: on }) =>
        Promise.all([on<boolean>(SHOWN, (event) => open(event.payload)), on(HIDDEN, () => type())]),
      )
      .then((stops) => () => {
        for (const each of stops) each();
      })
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

  // The keyboard belongs to the bar, except where the step has a field of its
  // own. What was asked is selected, ready to be written over.
  useEffect(() => {
    if (step.kind === "unknownPlace") return;
    box.current?.focus();
    if (step.kind !== "typing" && step.kind !== "listening") box.current?.select();
  }, [step]);

  const aloud = Boolean(info?.speaks && request?.spoken);
  useEffect(() => {
    const line = LINES[step.kind];
    if (aloud && line) say(line);
  }, [step, aloud, say]);

  // Whoever has begun on the next one isn't done here.
  const begun = text.trim() !== (request?.text ?? "");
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
    if (picked && !begun) {
      event.preventDefault();
      picked.pick();
    }
  };

  const listening = step.kind === "listening";
  // Where nothing has come of anything yet, or nothing could.
  const lost = ["typing", "unclear", "beyond", "silent"].includes(step.kind);
  const again = info?.hears ? (
    <button type="button" className="assistant__quiet" onClick={() => void listen()}>
      {t("assistant.say-again")}
    </button>
  ) : null;
  const below = listening ? null : body();

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: keys for the whole window, and moving it
    <div className={`assistant${up ? " assistant--up" : ""}`} onKeyDown={onKeyDown} {...drag}>
      <div className="assistant__page" ref={setRoot}>
        {/* Never leaves, and never moves: the keyboard is always in it. */}
        <form
          className={`assistant__bar${step.kind === "working" ? " is-working" : ""}`}
          onSubmit={(event) => {
            event.preventDefault();
            if (listening) send();
            // What was just asked isn't asked again by a second Enter.
            else if (begun || step.kind === "failed") void ask({ text, spoken: false });
          }}
        >
          {listening && <Listening loudness={loudness} onSend={send} onCancel={() => type()} />}
          <input
            ref={box}
            type="text"
            value={text}
            maxLength={LIMITS.ASK}
            onChange={(event) => {
              const value = event.target.value;
              if (listening) return type(value);
              // The answer stays to be read while the next one is typed.
              hush();
              setText(value);
            }}
            placeholder={t("assistant.placeholder")}
            aria-label={t("assistant.placeholder")}
            className={listening ? "sr-only" : "assistant__input"}
          />
          {!listening && speaking && (
            <button
              type="button"
              className="assistant__small"
              onClick={hush}
              aria-label={t("assistant.stop-voice")}
              title={t("assistant.stop-voice")}
            >
              <Icon name="stop" className="size-3" />
            </button>
          )}
          {lost && !begun && (
            <button
              type="button"
              className="assistant__small"
              onClick={() => setExamples((shown) => !shown)}
              aria-expanded={examples}
              aria-label={t("assistant.can-ask")}
              title={t("assistant.can-ask")}
            >
              ?
            </button>
          )}
          {!listening && begun && text.trim() ? (
            <button
              type="submit"
              className="assistant__round"
              aria-label={t("assistant.send")}
              title={t("assistant.send")}
            >
              <Icon name="send" className="size-3.5" />
            </button>
          ) : (
            !listening &&
            info?.hears && (
              <button
                type="button"
                className="assistant__round"
                onClick={() => void listen()}
                aria-label={t("assistant.speak")}
                title={t("assistant.speak")}
              >
                <Icon name="mic" className="size-4" />
              </button>
            )
          )}
        </form>

        {(below || examples) && (
          <div className="assistant__body" key={step.kind}>
            {missing && (step.kind === "change" || isAnswer(step)) && (
              <p className="assistant__muted mb-2">
                {t("assistant.no-plan").replace("{title}", missing)}
              </p>
            )}
            {guessed && isAnswer(step) && (
              <p className="assistant__muted mb-1">{t("assistant.guessed")}</p>
            )}
            <Say value={aloud ? say : null}>
              {isAnswer(step) ? <div className="assistant__answers">{below}</div> : below}
            </Say>
            {examples && step.kind !== "help" && (
              <Examples onPick={(example) => void ask({ text: example, spoken: false })} />
            )}
            {info?.standIn && <p className="assistant__stand-in">{t("assistant.stand-in")}</p>}
          </div>
        )}
        <p className="sr-only" role="status">
          {step.kind === "working" && t("assistant.working")}
        </p>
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
        // Two close meanings are the whole question; the words in the bar
        // are the way out. Unrelated ones may all be wrong.
        if (isPageOrBill(now.actions)) return actions;
        const other = () => type(request?.text);
        return [...actions, { id: "other", label: t("assistant.something-else"), pick: other }];
      }
      case "perhaps":
        return [
          {
            id: "page",
            ...actionText({ kind: "look", look: now.page }, t),
            pick: () => look(now.page),
          },
        ];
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
      case "listening":
      case "working":
        return null;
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
              <span className="assistant__title block">{step.done.title}</span>
              <span className="assistant__note truncate">{step.done.about}</span>
            </span>
            <button
              type="button"
              className="assistant__quiet"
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
          <p className="assistant__title" role="status">
            {step.text}
          </p>
        );
      case "noPlan":
        return (
          <div className="assistant__answers">
            <section aria-live="polite">
              <h1 className="assistant__title">
                {t("assistant.no-plan").replace("{title}", step.title)}
              </h1>
              <p className="assistant__note">{t("assistant.no-plan-hint")}</p>
            </section>
            <PageButton route="/events" />
          </div>
        );
      case "choose":
        return (
          <Choices
            title={t(isPageOrBill(step.actions) ? "assistant.page-or-bill" : "assistant.which")}
            choices={choices}
          />
        );
      case "perhaps":
        return <Choices title={t("assistant.perhaps")} choices={choices} />;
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
            <p className="assistant__note">{t("assistant.several-hint")}</p>
          </section>
        );
      case "help":
        return (
          <section aria-live="polite">
            <h1 className="assistant__title mb-1">{t("assistant.can-ask")}</h1>
            <Examples onPick={(example) => void ask({ text: example, spoken: false })} />
          </section>
        );
      case "unclear":
        return (
          <section aria-live="polite">
            <h1 className="assistant__title">{t("assistant.unclear")}</h1>
            <p className="assistant__note">{t("assistant.unclear-hint")}</p>
          </section>
        );
      case "beyond":
        return (
          <section aria-live="polite">
            <h1 className="assistant__title">{t("assistant.beyond")}</h1>
            <p className="assistant__note">{t("assistant.beyond-hint")}</p>
          </section>
        );
      case "silent":
        return (
          <section aria-live="polite">
            <h1 className="assistant__title">{t("assistant.silent")}</h1>
            <p className="assistant__note">{t("assistant.silent-hint")}</p>
          </section>
        );
      case "failed":
        return (
          <section role="alert">
            <h1 className="assistant__title">{t("assistant.failed")}</h1>
            <button
              type="button"
              className="assistant__btn mt-2.5 mb-0.5"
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
    t("assistant.example-day"),
    t("assistant.example-time"),
    t("assistant.example-plan"),
  ];
  return (
    <div>
      {examples.map((example) => (
        <button
          type="button"
          key={example}
          className="assistant__try"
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
      <p className="assistant__note">{t("assistant.unknown-place-hint")}</p>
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
      <div className="assistant__foot justify-end">
        {again}
        <button type="submit" disabled={!right.trim()} className="assistant__gold">
          {t("assistant.use-name")}
        </button>
      </div>
    </form>
  );
}

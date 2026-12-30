import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { Icon, type IconName } from "../../shared/components/icon";
import { useSettings } from "../../shared/context/settings-context";
import { useAssistant, useAssistantParts } from "../../shared/lib/assistant";
import type { Language } from "../../shared/lib/i18n";
import { api } from "../../shared/lib/ipc";
import { LIMITS } from "../../shared/lib/limits";
import { placeName } from "../../shared/lib/places";
import { announcePlansChanged } from "../../shared/lib/plans-changed";
import { isLinux, isWindows } from "../../shared/lib/platform";
import { useShortcutRecorder } from "../../shared/lib/shortcut";
import type { AssistantAction } from "../../types/api/AssistantAction";
import type { AssistantChange } from "../../types/api/AssistantChange";
import type { AssistantLook } from "../../types/api/AssistantLook";
import type { WorldPlace } from "../../types/api/WorldPlace";
import { fuelName, fuelNepaliName, metalName, metalNepaliName } from "../bazar/_lib/format";
import { AnswerTo } from "./_components/answer-to";
import { WorldTimeAnswer } from "./_components/answers";
import { AskKeys, areToLearn, NewKeys } from "./_components/ask-keys";
import { ChangeCard, type Done } from "./_components/change-card";
import { type Choice, Choices } from "./_components/choices";
import { DayName } from "./_components/day-name";
import { Action, Foot, FootPlace } from "./_components/foot";
import { ExampleRequest, READY, type Ready, ReadyRow } from "./_components/idle";
import { type Hearing, Listening, MOMENTS, NOT_YET } from "./_components/listening";
import { PlanWhen } from "./_components/move-card";
import { OpenPage, openPage } from "./_components/page-button";
import { Together } from "./_components/together";
import { clocksOf } from "./_lib/clocks";
import { Begun, KEY_LABELS } from "./_lib/keys";
import { isAnswered, pageOf, screenName } from "./_lib/screens";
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
/** An open microphone and nobody speaking, for this long: it says so. */
const DEAF_MS = 2500;

type Step =
  | { kind: "typing" }
  | { kind: "listening" }
  | { kind: "working" }
  | { kind: "answer"; look: AssistantLook }
  | { kind: "page"; route: string }
  | { kind: "time"; place: WorldPlace; look: AssistantLook }
  | { kind: "together"; looks: AssistantLook[] }
  | { kind: "chooseBill" }
  | { kind: "change"; change: AssistantChange }
  | { kind: "done"; done: Done }
  | { kind: "undone"; text: string }
  | { kind: "noPlan"; title: string }
  | { kind: "choose"; actions: AssistantAction[] }
  | { kind: "perhaps"; look: AssistantLook }
  | { kind: "choosePlace"; places: WorldPlace[]; look: AssistantLook }
  | { kind: "unknownPlace"; name: string }
  | { kind: "several" }
  | { kind: "help" }
  | { kind: "unclear" }
  | { kind: "beyond" }
  | { kind: "silent" }
  | { kind: "refused" }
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
  page: spoken.onPage,
  several: spoken.several,
  help: spoken.help,
  unclear: spoken.unclear,
  beyond: spoken.beyond,
  failed: spoken.failed,
};

const SLOW_MS = 4000;
/** Where it is over, and the next thing can be asked. */
const ASK_NEXT: Step["kind"][] = ["answer", "time", "together", "page", "noPlan", "done", "undone"];
/** Where it may have been heard wrong, so saying it again is offered. */
const AGAIN: readonly Step["kind"][] = ["perhaps", "unknownPlace", "unclear", "beyond", "silent"];

interface Request {
  text: string;
  spoken: boolean;
}

/**
 * The assistant: one slim bar over whatever app is in front, for a request
 * typed or spoken.
 *
 * It has three parts. The bar holds what is being asked, at every step. The
 * last row always says what can be done now, with its keys: things to ask,
 * how to end a spoken request, where an answer is from. Between them is what
 * came of the request, the only part that gets taller.
 *
 * What was asked, or heard, stays in the bar and is selected: typing writes
 * the next request over it, and a click puts a wrong word right. Questions
 * are answered at once; anything that would change what is saved waits on a
 * card for a yes. What was asked aloud is also answered aloud; what was typed
 * never is.
 */
export function AssistantWindow() {
  const { t, language } = useSettings();
  const info = useAssistant();
  const [step, setStep] = useState<Step>({ kind: "typing" });
  const [request, setRequest] = useState<Request | null>(null);
  const [text, setText] = useState("");
  /** A plan that was to be changed and isn't there, above what the request
   * comes to without it. */
  const [missing, setMissing] = useState<string | null>(null);
  /** What is shown is only the closest thing to what was asked. */
  const [guess, setGuess] = useState(false);
  const [hearing, setHearing] = useState<Hearing>(NOT_YET);
  const parts = useAssistantParts();
  const first = Boolean(parts?.first && parts.have.includes("understands"));
  /** This is the first answer anyone got here, so it also says how to ask
   * from anywhere. */
  const [newcomer, setNewcomer] = useState(false);
  /** Which of the things ready to ask the arrow keys are on. */
  const [picked, setPicked] = useState(-1);
  const { speaking, say, hush } = useVoice();
  const [bar, setBar] = useState<HTMLElement | null>(null);
  const [body, setBody] = useState<HTMLElement | null>(null);
  const [foot, setFoot] = useState<HTMLElement | null>(null);
  const [actions, setActions] = useState<HTMLElement | null>(null);
  const box = useRef<HTMLInputElement>(null);
  const drag = useDrag();
  // Every new request, and closing, makes an answer still on its way stale.
  const turn = useRef(0);
  // A double click on Save would land its second click below a window that
  // shrank at once.
  const up = useFitHeight([bar, foot], body, step.kind === "done" || step.kind === "undone");

  const look = useCallback((look: AssistantLook) => {
    if (look.kind === "worldTime") {
      const places = clocksOf(look.found);
      const only = places.length === 1 ? places[0] : undefined;
      if (only) setStep({ kind: "time", place: only, look });
      else if (places.length > 1) setStep({ kind: "choosePlace", places, look });
      else setStep({ kind: "unknownPlace", name: look.place });
    } else if (look.kind === "bill" && !look.bill) setStep({ kind: "chooseBill" });
    else if (isAnswered(look)) setStep({ kind: "answer", look });
    else openPage(pageOf(look));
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

  /** A new request: whatever the last one left is over. */
  const begin = useCallback(
    (asked: Request | null) => {
      hush();
      setPicked(-1);
      setMissing(null);
      setGuess(false);
      setNewcomer(false);
      setRequest(asked);
      setText(asked?.text ?? "");
      return ++turn.current;
    },
    [hush],
  );

  const ask = useCallback(
    async (asked: Request) => {
      const words = asked.text.trim();
      if (!words) return;
      const mine = begin({ ...asked, text: words });
      setStep({ kind: "working" });
      try {
        const reply = await api.assistantAsk(words);
        if (mine !== turn.current) return;
        if (reply.kind === "act") {
          setMissing(reply.missing);
          const page = reply.action.kind === "look" && reply.action.look;
          // Another window in place of an answer, unasked, is a surprise.
          if (page && page.kind === "openScreen" && !page.asked) {
            setStep({ kind: "page", route: page.route });
          } else act(reply.action);
        } else if (reply.kind === "perhaps" && isAnswered(reply.look)) {
          setGuess(true);
          look(reply.look);
        } else if (reply.kind === "unsure") setStep({ kind: "choose", actions: reply.choices });
        else setStep(reply);
      } catch {
        if (mine === turn.current) setStep({ kind: "failed" });
      }
    },
    [act, begin, look],
  );

  /** One of the things most open this for: there is nothing to make out. */
  const askReady = (ready: Ready) => {
    const mine = begin({ text: t(ready.asks), spoken: false });
    if (ready.look === "nepse") return look({ kind: "nepse" });
    if (ready.look === "weather") {
      return look({ kind: "weather", asked: null, place: null, on: null });
    }
    api
      .today()
      .then((today) => mine === turn.current && look({ kind: "day", date: today.nepali }))
      .catch(() => mine === turn.current && setStep({ kind: "failed" }));
  };

  const listen = useCallback(async () => {
    // Quiet first, or it would hear itself.
    const mine = begin(null);
    setHearing(NOT_YET);
    setStep({ kind: "listening" });
    let opened: number | undefined;
    try {
      const heard = await api.assistantListen((now) => {
        if (mine !== turn.current) return;
        if (now.kind === "closed") return setStep({ kind: "working" });
        if (now.kind === "asks") return setHearing((before) => ({ ...before, asks: true }));
        if (now.kind === "words") return setHearing((before) => ({ ...before, words: now.text }));
        opened ??= performance.now();
        const deaf = !now.voice && performance.now() - opened > DEAF_MS;
        setHearing(({ loudness, words }) => ({
          asks: false,
          loudness: [...loudness.slice(1 - MOMENTS), now.loudness],
          words,
          pause: now.pause,
          deaf,
        }));
      });
      if (mine !== turn.current) return;
      if (heard.kind === "words") void ask({ text: heard.text, spoken: true });
      else if (heard.kind === "nothing") setStep({ kind: "silent" });
      else if (heard.kind === "refused") setStep({ kind: "refused" });
    } catch {
      if (mine === turn.current) setStep({ kind: "failed" });
    }
  }, [ask, begin]);

  /** What was said is all there is: no waiting for the pause after it. */
  const send = () => {
    if (hearing.loudness.length === 0) return;
    setStep({ kind: "working" });
    void api.assistantListenEnd(true).catch(() => {});
  };

  /** Back to the bar alone, empty or holding what was asked to be corrected. */
  const type = useCallback(
    (start = "") => {
      begin(null);
      void api.assistantListenEnd(false).catch(() => {});
      setText(start);
      setStep({ kind: "typing" });
    },
    [begin],
  );

  const close = useCallback(() => {
    turn.current += 1;
    hush();
    void api.assistantHide().catch(() => {});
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

  const listening = step.kind === "listening";
  const working = step.kind === "working";
  const typing = step.kind === "typing";
  const refused = step.kind === "refused";
  // The models are read from the disk for the first question, which can take
  // a while: said, or it looks stuck.
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    if (!working) return setSlow(false);
    const wait = setTimeout(() => setSlow(true), SLOW_MS);
    return () => clearTimeout(wait);
  }, [working]);
  // An empty bar goes away with a click elsewhere. An answer stays: it is
  // often wanted beside the work it was asked for.
  const keep = !typing && !listening && !refused;
  useEffect(() => {
    void api.assistantKeep(keep).catch(() => {});
  }, [keep]);

  const answered = ASK_NEXT.includes(step.kind);
  useEffect(() => {
    if (!answered || !first) return;
    setNewcomer(true);
    void api.assistantMet().catch(() => {});
  }, [answered, first]);

  const aloud = Boolean(info?.speaks && request?.spoken);
  useEffect(() => {
    const line = LINES[step.kind];
    if (aloud && line) say(line);
  }, [step, aloud, say]);

  const keys = useShortcutRecorder("assistant");
  const setting = !listening && !working && (keys.recording || keys.problem !== null);
  const teaches = newcomer && areToLearn(keys);
  const { load, forget } = keys;
  // Pressed, or changed in Settings, since the window was last looked at.
  useEffect(() => {
    if (typing || listening) load();
  }, [typing, listening, load]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: at every new step
  useEffect(forget, [step, forget]);
  useEffect(() => {
    if (!keys.recording) box.current?.focus();
  }, [keys.recording]);

  // Whoever has begun on the next one isn't done here.
  const begun = !listening && !working && text.trim() !== (request?.text ?? "");
  useEffect(() => {
    if (begun || setting || (step.kind !== "done" && step.kind !== "undone")) return;
    const timer = window.setTimeout(close, step.kind === "done" ? DONE_MS : 1500);
    return () => window.clearTimeout(timer);
  }, [step, begun, setting, close]);

  const onKeyDown = (event: React.KeyboardEvent) => {
    // A key that confirms a word in a Nepali input method isn't ours.
    if (event.nativeEvent.isComposing || event.defaultPrevented) return;
    if (event.key === "Escape") {
      event.preventDefault();
      if (listening || working || step.kind === "change" || (typing && text)) type();
      else close();
      return;
    }
    if (!typing || text) return;
    const by = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
    if (!by) return;
    event.preventDefault();
    setPicked((now) =>
      now < 0 ? (by > 0 ? 0 : READY.length - 1) : (now + by + READY.length) % READY.length,
    );
  };

  const submit = () => {
    const ready = typing && !text ? READY[picked] : undefined;
    if (listening) send();
    else if (ready) askReady(ready);
    // What was just asked isn't asked again by a second Enter, unless it was
    // done and taken back.
    else if (begun || (step.kind === "undone" && text.trim())) void ask({ text, spoken: false });
  };

  const words = working ? (request?.text ?? hearing.words) : null;

  return (
    <Begun value={begun}>
      <FootPlace value={actions}>
        {/* biome-ignore lint/a11y/noStaticElementInteractions: keys for the whole window, and moving it */}
        <div
          className={`assistant${up ? " assistant--up" : ""}`}
          style={
            { "--voice": listening ? (hearing.loudness.at(-1) ?? 0) : 0 } as React.CSSProperties
          }
          onKeyDown={onKeyDown}
          {...drag}
        >
          {/* Never leaves, and never moves: the keyboard is always in it. */}
          <form
            ref={setBar}
            className="assistant__bar"
            onSubmit={(event) => {
              event.preventDefault();
              submit();
            }}
          >
            {listening && <Listening hearing={hearing} first={first} onSend={send} />}
            {working && (
              <p className="assistant__words">
                <span className="assistant__thinking">{words || t("assistant.working")}</span>
              </p>
            )}
            <div className={listening || working ? "sr-only" : "assistant__box"}>
              <input
                ref={box}
                type="text"
                value={text}
                maxLength={LIMITS.ASK}
                onChange={(event) => {
                  const { value } = event.target;
                  if (listening || working) return type(value);
                  // The answer stays to be read while the next one is typed.
                  hush();
                  setPicked(-1);
                  setText(value);
                }}
                aria-label={t("assistant.placeholder")}
                autoComplete="off"
                spellCheck={false}
                className="assistant__input"
              />
              {!text && <ExampleRequest />}
            </div>
            {keep && !working && (
              <button
                type="button"
                className="assistant__small"
                onClick={close}
                aria-label={t("assistant.close")}
                title={`${t("assistant.close")} (Esc)`}
              >
                <Icon name="close" className="size-3" />
              </button>
            )}
            {!listening &&
              (begun && text.trim() ? (
                <button
                  type="submit"
                  className="assistant__round"
                  aria-label={t("assistant.send")}
                  title={`${t("assistant.send")} (↵)`}
                >
                  <Icon name="send" className="size-4" />
                </button>
              ) : (
                info?.hears && (
                  <button
                    type="button"
                    className="assistant__round"
                    disabled={working}
                    onClick={() => void listen()}
                    aria-label={t("assistant.speak")}
                    title={t("assistant.speak")}
                  >
                    <Icon name="mic" className="size-4" />
                  </button>
                )
              ))}
          </form>

          <div className="assistant__middle">
            <div ref={setBody}>
              {keep && !working && (
                <div className="assistant__body" key={step.kind}>
                  {missing && ["answer", "time", "together", "change"].includes(step.kind) && (
                    <p className="assistant__muted mb-2">
                      {t("assistant.no-plan").replace("{title}", missing)}
                    </p>
                  )}
                  {guess && ["answer", "time"].includes(step.kind) && (
                    <p className="assistant__muted mb-2">{t("assistant.guess")}</p>
                  )}
                  <Say value={aloud ? say : null}>{result()}</Say>
                  {info?.standIn && (
                    <p className="assistant__stand-in">{t("assistant.stand-in")}</p>
                  )}
                </div>
              )}
            </div>
          </div>

          <div className="assistant__now" ref={setFoot}>
            {typing && !text && <ReadyRow picked={picked} onPick={askReady} />}
            {listening && (
              <p
                className={`assistant__hint${hearing.deaf ? " is-deaf" : ""}`}
                role={hearing.deaf || hearing.asks ? "alert" : undefined}
              >
                {hearing.asks ? (
                  t("assistant.press-allow")
                ) : hearing.deaf ? (
                  t("assistant.cant-hear")
                ) : (
                  <>
                    {t("assistant.pause-or")}{" "}
                    <kbd className="assistant__key">{KEY_LABELS.enter}</kbd>
                  </>
                )}
              </p>
            )}
            {refused && !begun && (
              <p className="assistant__hint" role="alert">
                {t("assistant.refused")}
              </p>
            )}
            {working && (
              <p className="assistant__hint" role="status">
                {t(slow ? "assistant.first-time" : "assistant.working")}
              </p>
            )}
            {speaking && !listening && !setting && (
              <button type="button" className="assistant__act" onClick={hush}>
                <span className="assistant__talk" aria-hidden="true">
                  <i />
                  <i />
                  <i />
                </span>
                {t("assistant.stop-voice")}
              </button>
            )}
            {!speaking && !begun && !setting && !teaches && info?.hears && answered && (
              <button
                type="button"
                className="assistant__act assistant__act--speak"
                onClick={() => void listen()}
              >
                <Icon name="mic" className="size-3.5 shrink-0" />
                {t("assistant.speak")}
              </button>
            )}
            {!begun &&
              answered &&
              (setting ? (
                <NewKeys recorder={keys} />
              ) : (
                <AskKeys recorder={keys} inWords={teaches} />
              ))}
            <div className="assistant__actions" ref={setActions} hidden={begun} />
            {begun && text.trim() && (
              <div className="assistant__actions">
                <button
                  type="button"
                  className="assistant__act assistant__act--main"
                  onClick={submit}
                >
                  {t("assistant.ask-now")}
                  <kbd className="assistant__key">{KEY_LABELS.enter}</kbd>
                </button>
              </div>
            )}
            {!setting && <Foot>{next()}</Foot>}
          </div>
        </div>
      </FootPlace>
    </Begun>
  );

  /** What can be done at this step, in the last row. The cards for a change
   * have their own. */
  function next(): ReactNode {
    switch (step.kind) {
      case "listening":
      case "working":
        return (
          <>
            {listening && hearing.deaf && (
              <SoundSettings label={t("assistant.change-microphone")} />
            )}
            <Action label={t("assistant.cancel")} shortcut="escape" onPress={() => type()} />
          </>
        );
      case "refused":
        return (
          <SoundSettings
            refused
            label={t("assistant.open-settings").replace("{system}", isWindows ? "Windows" : "Mac")}
          />
        );
      case "answer":
      case "time":
        return <OpenPage key={request?.text} look={step.look} />;
      case "together": {
        const [first] = step.looks;
        const one = new Set(step.looks.map((look) => look.kind)).size === 1;
        return first && one && <OpenPage key={request?.text} look={first} />;
      }
      case "noPlan":
        return <OpenPage look={{ kind: "openScreen", route: "/events", asked: true }} />;
      case "page":
        return (
          <OpenPage
            key={request?.text}
            look={{ kind: "openScreen", route: step.route, asked: true }}
          />
        );
      case "done":
        return <Action label={t("notes.undo")} shortcut="undo" onPress={undo} />;
      case "failed":
        return (
          <Action
            label={t("assistant.try-again")}
            shortcut="enter"
            tone="main"
            onPress={() => (request ? void ask(request) : type())}
          />
        );
      default:
        return (
          <>
            {AGAIN.includes(step.kind) && info?.hears && (
              <Action label={t("assistant.say-again")} icon="mic" onPress={() => void listen()} />
            )}
            {["unclear", "beyond"].includes(step.kind) && (
              <Action
                label={t("assistant.examples")}
                tone="main"
                shortcut="enter"
                onPress={() => setStep({ kind: "help" })}
              />
            )}
          </>
        );
    }
  }

  function undo() {
    if (step.kind !== "done") return;
    const text = step.done.undone;
    api
      .assistantUndo()
      .then(() => {
        void announcePlansChanged();
        setStep({ kind: "undone", text });
      })
      .catch(() => setStep({ kind: "failed" }));
  }

  function result(): ReactNode {
    switch (step.kind) {
      case "typing":
      case "listening":
      case "working":
      case "refused":
        return null;
      case "time":
        return <WorldTimeAnswer place={step.place} />;
      case "answer":
        return <AnswerTo look={step.look} />;
      case "together":
        return <Together looks={step.looks} onLook={look} />;
      case "change":
        return (
          <ChangeCard
            change={step.change}
            onCancel={() => type()}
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
            <Icon name="checkmark" className="size-6 shrink-0 text-positive" />
            <div className="min-w-0 flex-1">
              <p className="assistant__title">{step.done.title}</p>
              <p className="assistant__note truncate">{step.done.about}</p>
            </div>
          </div>
        );
      case "undone":
        return (
          <p className="assistant__title" role="status">
            {step.text}
          </p>
        );
      case "page":
        return (
          <Told
            title={t("assistant.on-page").replace("{screen}", screenName(step.route, t))}
            hint={t("assistant.on-page-hint")}
          />
        );
      case "noPlan":
        return (
          <Told
            title={t("assistant.no-plan").replace("{title}", step.title)}
            hint={t("assistant.no-plan-hint")}
          />
        );
      case "choose": {
        const choices = step.actions.map((action, index) => ({
          id: String(index),
          ...nameOf(action, t, language),
          pick: () => act(action),
        }));
        // Two close meanings are the whole question; the words in the bar
        // are the way out. Unrelated ones may all be wrong.
        if (isPageOrBill(step.actions)) {
          return <Choices title={t("assistant.page-or-bill")} choices={quietly(choices)} />;
        }
        const other = {
          id: "other",
          label: t("assistant.something-else"),
          pick: () => type(request?.text),
        };
        return <Choices title={t("assistant.which")} choices={quietly([...choices, other])} />;
      }
      case "perhaps": {
        const guess: Choice = {
          id: "guess",
          ...nameOf({ kind: "look", look: step.look }, t, language),
          pick: () => look(step.look),
        };
        return <Choices title={t("assistant.perhaps")} choices={quietly([guess])} />;
      }
      case "choosePlace":
        return (
          <Choices
            title={t("assistant.which-place")}
            choices={quietly(
              step.places.map((place) => ({
                id: place.timeZone,
                label: place.name,
                note: place.country,
                pick: () => setStep({ kind: "time", place, look: step.look }),
              })),
            )}
          />
        );
      case "chooseBill":
        return (
          <Choices
            title={t("assistant.which-bill")}
            choices={quietly([
              {
                id: "electricity",
                icon: "bolt",
                label: t("electricity.title"),
                pick: () => look({ kind: "bill", bill: "electricity" }),
              },
              {
                id: "internet",
                icon: "wifi",
                label: t("internet.title"),
                pick: () => look({ kind: "bill", bill: "internet" }),
              },
              {
                id: "other",
                icon: "bills",
                label: t("assistant.another-bill"),
                note: t("assistant.another-bill-note"),
                pick: () => openPage("/bills"),
              },
            ])}
          />
        );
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
          />
        );
      case "several":
        return <Told title={t("assistant.several")} hint={t("assistant.several-hint")} />;
      case "help":
        return (
          <Choices
            title={t("assistant.can-ask")}
            choices={quietly(
              [
                t("assistant.example-day"),
                t("assistant.example-time"),
                t("assistant.example-plan"),
              ].map((example) => ({
                id: example,
                label: example,
                pick: () => void ask({ text: example, spoken: false }),
              })),
            )}
          />
        );
      case "unclear":
        return <Told title={t("assistant.unclear")} hint={t("assistant.unclear-hint")} />;
      case "beyond":
        return <Told title={t("assistant.beyond")} hint={t("assistant.beyond-hint")} />;
      case "silent":
        return <Told title={t("assistant.silent")} hint={t("assistant.silent-hint")} />;
      case "failed":
        return <Told title={t("assistant.failed")} />;
    }
  }

  /** Whoever has picked needn't hear the question to its end. */
  function quietly(choices: Choice[]): Choice[] {
    return choices.map((choice) => ({
      ...choice,
      pick: () => {
        hush();
        choice.pick();
      },
    }));
  }
}

/** Leads to where the computer itself decides about the microphone. */
function SoundSettings({ label, refused = false }: { label: string; refused?: boolean }) {
  if (isLinux) return null;
  return (
    <Action
      label={label}
      tone="main"
      onPress={() => void api.assistantSoundSettings(refused).catch(() => {})}
    />
  );
}

/** Said in an answer's place, when there is none. */
function Told({ title, hint }: { title: string; hint?: string }) {
  return (
    <section role={hint ? undefined : "alert"} aria-live="polite">
      <h1 className="assistant__title">{title}</h1>
      {hint && <p className="assistant__note">{hint}</p>}
    </section>
  );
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

type TFn = ReturnType<typeof useSettings>["t"];

/** What an action is, on a button that does it. */
function nameOf(
  action: AssistantAction,
  t: TFn,
  language: Language,
): Pick<Choice, "label" | "note" | "icon"> {
  if (action.kind === "change") {
    const { change } = action;
    switch (change.kind) {
      case "savePlan":
        return {
          icon: "calendar",
          label: t("assistant.save-as-plan").replace("{title}", change.plan.title),
        };
      case "movePlan":
        return {
          icon: "calendar",
          label: t("assistant.move").replace("{title}", change.moving.title),
          note: <PlanWhen plan={change.moving} />,
        };
      case "removePlan":
      case "tickPlan":
        return {
          icon: "calendar",
          label: t(
            change.kind === "removePlan" ? "assistant.remove-this" : "assistant.tick-this",
          ).replace("{title}", change.plan.title),
          note: <PlanWhen plan={change.plan} />,
        };
      case "addNote":
        return {
          icon: "notes",
          label: t("assistant.add-note").replace(
            "{note}",
            change.to?.title ?? t("assistant.todays-note"),
          ),
          note: change.text,
        };
      case "payBill":
        return {
          icon: "bills",
          label: t("assistant.paid-this").replace("{title}", change.bill.title),
          note: change.bill.due ? <DayName date={change.bill.due} /> : undefined,
        };
      case "logWater":
        return { icon: "notes", label: t("assistant.log-water") };
    }
  }
  const { look } = action;
  switch (look.kind) {
    case "worldTime":
      return { icon: "clock", label: t("assistant.time-in").replace("{place}", look.place) };
    case "day":
      return { icon: "calendar", label: <DayName date={look.date} /> };
    case "festival":
      return { icon: "calendar", label: look.name };
    case "bill":
      return look.bill
        ? {
            icon: "bills",
            label: t(look.bill === "electricity" ? "electricity.title" : "internet.title"),
          }
        : {
            icon: "bills",
            label: t("assistant.find-bill"),
            note: t("assistant.find-bill-note"),
          };
    case "nepse":
      return { icon: "interest", label: t("assistant.nepse") };
    case "weather":
      return { icon: "weather", label: <WeatherName look={look} /> };
    case "share":
      return { icon: "interest", label: look.company };
    case "metal":
      return {
        icon: "interest",
        label: language === "ne" ? metalNepaliName(look.metal) : metalName(look.metal),
      };
    case "fuel":
      return {
        icon: "interest",
        label: language === "ne" ? fuelNepaliName(look.fuel) : fuelName(look.fuel),
      };
    case "forex":
      return {
        icon: "interest",
        label: look.from_npr
          ? `Rs ${look.amount} → ${look.currency}`
          : `${look.amount} ${look.currency}`,
      };
    case "rashifal":
      return { icon: "openExternal", label: t("tab.rashifal") };
    case "nextHoliday":
      return { icon: "calendar", label: t("assistant.next-holiday") };
    case "plans":
      return { icon: "calendar", label: t("assistant.your-plans") };
    case "contact":
      return { icon: "openExternal", label: look.name };
    case "news":
      return { icon: "openExternal", label: t("screen.news") };
    case "water":
      return { icon: "openExternal", label: t("assistant.water-today") };
    case "land":
    case "weight":
    case "vat":
    case "interest":
      return { icon: "interest", label: t(`tools.${look.kind}`) };
    default: {
      const route = pageOf(look);
      return {
        icon: iconOf(route),
        label: t("assistant.open-the-page").replace("{screen}", screenName(route, t)),
        note: route === "/bills" ? t("assistant.all-bills") : undefined,
      };
    }
  }
}

function iconOf(route: string): IconName {
  return route.startsWith("/bills") ? "bills" : "openExternal";
}

function WeatherName({ look }: { look: Extract<AssistantLook, { kind: "weather" }> }) {
  const { t, language } = useSettings();
  const place = look.place ? placeName(look.place, language) : look.asked;
  return [t("screen.weather"), place].filter(Boolean).join(" · ");
}

/** No clock is kept for that name: said plainly, and asked again, never
 * answered with somewhere else. */
function UnknownPlace({ name, onName }: { name: string; onName: (name: string) => void }) {
  const { t } = useSettings();
  const [right, setRight] = useState(name);
  return (
    <section aria-live="polite">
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
      <Foot>
        <Action
          label={t("assistant.use-name")}
          shortcut="enter"
          tone="main"
          disabled={!right.trim()}
          onPress={() => onName(right)}
        />
      </Foot>
    </section>
  );
}

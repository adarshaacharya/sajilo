import { type ReactNode, useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Icon, type IconName } from "../../shared/components/icon";
import { useSettings } from "../../shared/context/settings-context";
import { useAssistant, useAssistantParts } from "../../shared/lib/assistant";
import { api } from "../../shared/lib/ipc";
import { LIMITS } from "../../shared/lib/limits";
import { placeName } from "../../shared/lib/places";
import { announcePlansChanged } from "../../shared/lib/plans-changed";
import { isLinux, isWindows } from "../../shared/lib/platform";
import { radio } from "../../shared/lib/radio-remote";
import { useShortcutRecorder } from "../../shared/lib/shortcut";
import type { AssistantAction } from "../../types/api/AssistantAction";
import type { AssistantChange } from "../../types/api/AssistantChange";
import type { AssistantDeed } from "../../types/api/AssistantDeed";
import type { AssistantLook } from "../../types/api/AssistantLook";
import type { AssistantReply } from "../../types/api/AssistantReply";
import type { WorldPlace } from "../../types/api/WorldPlace";
import { fuelName, fuelNepaliName, metalName, metalNepaliName } from "../bazar/_lib/format";
import { AnswerTo } from "./_components/answer-to";
import { WorldTimeAnswer } from "./_components/answers";
import { AskKeys, areToLearn, keysOf, NewKeys } from "./_components/ask-keys";
import { ChangeCard, type Done } from "./_components/change-card";
import { type Choice, Choices } from "./_components/choices";
import { DayName } from "./_components/day-name";
import { DeedAnswer } from "./_components/deed-answer";
import { Action, Foot, FootPlace, KeyCap } from "./_components/foot";
import { ExampleRequest, READY, type Ready, ReadyRow } from "./_components/idle";
import { type Hearing, Listening, MOMENTS, NOT_YET } from "./_components/listening";
import { PlanWhen } from "./_components/move-card";
import { OpenPage, openPage } from "./_components/page-button";
import { Part } from "./_components/part";
import { RequestBox } from "./_components/request-box";
import {
  ACT,
  CHOICE,
  GLASS,
  GOLD,
  QUIET,
  ROUND,
  TITLE,
  TONES,
  WINDOW,
  WORDS,
} from "./_components/styles";
import { Talking } from "./_components/talking";
import { Together } from "./_components/together";
import { WasDone } from "./_components/was-done";
import { alertAbout, alertText } from "./_lib/alert-text";
import { clocksOf } from "./_lib/clocks";
import { doDeed } from "./_lib/do-deed";
import { DONE, nothing, SHOWN as ON_SCREEN, REFUSED, written } from "./_lib/found";
import { Begun, KEY_LABELS } from "./_lib/keys";
import { isAnswered, pageOf, screenName } from "./_lib/screens";
import { settingText } from "./_lib/setting-text";
import { spoken } from "./_lib/spoken";
import { useDrag } from "./_lib/use-drag";
import { useFitHeight } from "./_lib/use-fit-height";
import { useGlass } from "./_lib/use-glass";
import { type Tells, useVoice } from "./_lib/use-voice";
import { useWords, type Words } from "./_lib/use-words";

/** Sent each time the window is brought up again, or, with true, when its
 * shortcut is pressed in it; see `commands::assistant::shortcut_pressed`. */
const SHOWN = "sajilo://assistant-shown";
const HIDDEN = "sajilo://assistant-hidden";
/** Opened for the first time by a button with a microphone on it. */
let listensAtOnce = new URLSearchParams(window.location.search).has("listen");
/** Long enough to read what was done and reach Undo. */
const DONE_MS = 8000;
/** An open microphone and nobody speaking, for this long: it says so. */
const DEAF_MS = 2500;

type Step =
  | { kind: "typing" }
  | { kind: "listening" }
  | { kind: "working" }
  | { kind: "answer"; look: AssistantLook }
  /** `toChange`: something is changed there by hand, rather than looked up. */
  | { kind: "page"; route: string; toChange: boolean }
  | { kind: "time"; place: WorldPlace; look: AssistantLook }
  | { kind: "together"; looks: AssistantLook[] }
  | { kind: "chooseBill" }
  | { kind: "deed"; deed: AssistantDeed }
  | { kind: "change"; change: AssistantChange }
  | { kind: "done"; done: Done }
  | { kind: "undone"; text: string }
  | { kind: "between" }
  | { kind: "noPlan"; title: string }
  | { kind: "choose"; actions: AssistantAction[] }
  | { kind: "perhaps"; look: AssistantLook }
  | { kind: "choosePlace"; places: WorldPlace[]; look: AssistantLook }
  | { kind: "unknownPlace"; name: string }
  | { kind: "several" }
  | { kind: "rest" }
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
  rest: spoken.rest,
  help: spoken.help,
  unclear: spoken.unclear,
  beyond: spoken.beyond,
  failed: spoken.failed,
};

const SLOW_MS = 4000;
/** Where it is over, and the next thing can be asked. */
const ASK_NEXT: Step["kind"][] = [
  "answer",
  "deed",
  "time",
  "together",
  "page",
  "noPlan",
  "done",
  "undone",
  "rest",
];
/** An answer that hasn't come by now isn't waited for before the next one. */
const PATIENCE_MS = 10_000;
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
 * It has three parts. The bar holds what is being asked, at every step, and
 * all of it: a long request takes more lines. The
 * last row always says what can be done now, with its keys: things to ask,
 * how to end a spoken request, where an answer is from. Between them is what
 * came of the request, the only part that gets taller.
 *
 * What was asked, or heard, stays in the bar and is selected: typing writes
 * the next request over it, and a click puts a wrong word right. Questions
 * are answered at once; anything that would change what is saved waits on a
 * card for a yes. A request can hold several things, or one that needs what
 * another finds: they come one under the other, each when the one before it is
 * known or decided. What was asked aloud is also answered aloud; what was typed
 * never is.
 */
export function AssistantWindow() {
  const settings = useWords();
  const { t } = settings;
  const info = useAssistant();
  const [step, setStep] = useState<Step>({ kind: "typing" });
  /** What the same request came to before this step. */
  const [past, setPast] = useState<Step[]>([]);
  /** Whether the next thing in the request is being worked out. */
  const [more, setMore] = useState(false);
  const [request, setRequest] = useState<Request | null>(null);
  const [text, setText] = useState("");
  /** A plan that was to be changed and isn't there, above what the request
   * comes to without it. */
  const [missing, setMissing] = useState<string | null>(null);
  /** What is shown is only the closest thing to what was asked. */
  const [guess, setGuess] = useState(false);
  /** What was done at once has begun, and there is no more to it to see. */
  const [settled, setSettled] = useState(false);
  const settle = useCallback(() => setSettled(true), []);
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
  const box = useRef<HTMLTextAreaElement>(null);
  const drag = useDrag();
  // Every new request, and closing, makes an answer still on its way stale.
  const turn = useRef(0);
  // Whether anything may still come after the step on screen.
  const goes = useRef(false);
  const latest = useRef(step);
  latest.current = step;
  // Whether the shortcut would start listening: not over something half done.
  const speaks = useRef(true);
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

  /** Shows or does what was asked for, or brings the card a change waits on.
   * Nothing here can make the change: that is the card's, after a yes. */
  const show = useCallback(
    (action: AssistantAction) => {
      if (action.kind === "change") setStep({ kind: "change", change: action.change });
      else if (action.kind === "do") {
        setSettled(false);
        doDeed(action.deed);
        setStep({ kind: "deed", deed: action.deed });
      } else look(action.look);
    },
    [look],
  );

  /** A new request: whatever the last one left is over. */
  const begin = useCallback(
    (asked: Request | null) => {
      hush();
      goes.current = false;
      setPast([]);
      setMore(false);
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

  /** What came of the step on screen, and with it the next one, if there is
   * one. `page` is one that was to be opened instead of shown here. Answers
   * whether there was a next one. */
  const goOn = useCallback(
    async (results: string[], page?: string): Promise<boolean> => {
      if (!goes.current) return false;
      const mine = turn.current;
      setMore(true);
      let reply: AssistantReply | null = null;
      try {
        reply = await api.assistantNext(results);
      } catch {
        // What was answered and done so far stands.
      }
      if (mine !== turn.current) return false;
      setMore(false);
      if (!reply || !goes.current) {
        goes.current = false;
        return false;
      }
      const before: Step = page ? { kind: "page", route: page, toChange: false } : latest.current;
      if (STAYS.includes(before.kind)) setPast((all) => [...all, before]);
      if (reply.kind === "act") {
        setMissing(reply.missing);
        // Even one that was asked for: the answers before it are being read.
        const page = pageStep(reply.action);
        if (page) setStep(page);
        else show(reply.action);
      } else if (reply.kind === "unsure") setStep({ kind: "choose", actions: reply.choices });
      else if (reply.kind === "together" || reply.kind === "noPlan") setStep(reply);
      else setStep({ kind: "rest" });
      return true;
    },
    [show],
  );

  /** Does what was asked for. A page opens over this window, so only once
   * nothing else is left to do here. */
  const act = useCallback(
    async (action: AssistantAction) => {
      const route = pageFor(action);
      if (!route) return show(action);
      const mine = turn.current;
      if (!(await goOn([written(ON_SCREEN)], route)) && mine === turn.current) openPage(route);
    },
    [show, goOn],
  );

  /** Shows what was `heard` with its English words in English letters, where
   * the user wants that. The answer never waits for it, and nothing that was
   * typed meanwhile is lost to it. */
  const inEnglish = useCallback(async (heard: string) => {
    const mine = turn.current;
    const line = await api.assistantInEnglishLetters().catch(() => null);
    if (!line || mine !== turn.current) return;
    setRequest((now) => now && { ...now, text: line });
    setText((now) => (now === heard ? line : now));
  }, []);

  const ask = useCallback(
    async (asked: Request) => {
      const words = asked.text.trim();
      if (!words) return;
      const mine = begin({ ...asked, text: words });
      setStep({ kind: "working" });
      try {
        const reply = await api.assistantAsk(words);
        if (mine !== turn.current) return;
        if (asked.spoken) void inEnglish(words);
        goes.current = true;
        if (reply.kind === "act") {
          setMissing(reply.missing);
          const page = reply.action.kind === "look" && reply.action.look;
          // Another window in place of an answer, unasked, is a surprise.
          if (page && page.kind === "openScreen" && !page.asked) {
            setStep({ kind: "page", route: page.route, toChange: page.to_change });
          } else void act(reply.action);
        } else if (reply.kind === "perhaps" && isAnswered(reply.look)) {
          setGuess(true);
          look(reply.look);
        } else if (reply.kind === "unsure") setStep({ kind: "choose", actions: reply.choices });
        else setStep(reply);
      } catch {
        if (mine === turn.current) setStep({ kind: "failed" });
      }
    },
    [act, begin, inEnglish, look],
  );

  /** Takes in what each answer of this step finds, then goes on. */
  const tells = useMemo((): Tells | null => {
    const results: string[] = Array(waitsFor(step)).fill("");
    let left = results.length;
    if (left === 0) return null;
    return {
      found: (at, result) => {
        if (left === 0 || results[at]) return;
        results[at] = result;
        left -= 1;
        if (left === 0) void goOn(results);
      },
      enough: () => {
        if (left === 0) return;
        left = 0;
        void goOn(results);
      },
    };
  }, [step, goOn]);
  useEffect(() => {
    if (step.kind === "page") tells?.found(0, written(ON_SCREEN));
    if (step.kind === "noPlan") tells?.found(0, written(nothing("there is no such plan")));
    const timer = window.setTimeout(() => tells?.enough(), PATIENCE_MS);
    return () => window.clearTimeout(timer);
  }, [step, tells]);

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

  // Opened again, it is ready to type, over whatever it still shows. The
  // shortcut in it is the button beside the bar: it speaks, where that would.
  useEffect(() => {
    const open = (pressed: boolean) => {
      if (pressed && speaks.current) void listen();
      else if (!pressed && latest.current.kind === "listening") type();
      window.setTimeout(() => box.current?.focus(), 0);
    };
    open(listensAtOnce);
    listensAtOnce = false;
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
    if (step.kind === "typing" || step.kind === "listening") return;
    box.current?.select();
    // A long one is read from its start.
    box.current?.scrollTo(0, 0);
  }, [step]);

  const listening = step.kind === "listening";
  // The radio would be heard as words, and talked over.
  useEffect(() => radio.quiet(listening || speaking), [listening, speaking]);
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
    const line = step.kind === "page" && step.toChange ? spoken.changedOnPage : LINES[step.kind];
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
    const over =
      step.kind === "done" || step.kind === "undone" || (step.kind === "deed" && settled);
    if (begun || setting || more || !over) return;
    const timer = window.setTimeout(close, step.kind === "undone" ? 1500 : DONE_MS);
    return () => window.clearTimeout(timer);
  }, [step, settled, begun, setting, more, close]);

  speaks.current = !begun && !working && !["change", "between", "unknownPlace"].includes(step.kind);

  const onKeyDown = (event: React.KeyboardEvent) => {
    // A key that confirms a word in a Nepali input method isn't ours.
    if (event.nativeEvent.isComposing || event.defaultPrevented) return;
    if (event.key === "Escape") {
      event.preventDefault();
      if (step.kind === "change") void decline();
      else if (listening || working || (typing && text)) type();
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

  /** Not that one; whatever else was asked still stands. */
  const decline = async () => {
    if (!goes.current && past.length === 0) return type();
    hush();
    setStep({ kind: "between" });
    const mine = turn.current;
    if ((await goOn([written(REFUSED)])) || mine !== turn.current) return;
    // The answers before it are still wanted.
    const last = past.at(-1);
    if (!last) return type();
    setPast(past.slice(0, -1));
    setStep(last);
  };

  const words = working ? (request?.text ?? hearing.words) : null;
  const glass = useGlass();

  const notes = (
    <>
      {missing && ["answer", "time", "together", "change"].includes(step.kind) && (
        <p className="text-text-muted mb-2">{t("assistant.no-plan").replace("{title}", missing)}</p>
      )}
      {guess && ["answer", "time"].includes(step.kind) && (
        <p className="text-text-muted mb-2">{t("assistant.guess")}</p>
      )}
    </>
  );

  return (
    <Begun value={begun}>
      <FootPlace value={actions}>
        {/* biome-ignore lint/a11y/noStaticElementInteractions: keys for the whole window, and moving it */}
        <div
          data-up={up || undefined}
          className={`voice-glow h-screen ${glass ? GLASS : "bg-surface"} ${glass && isWindows ? "rounded-[8px]" : "rounded-2xl"} ${WINDOW}`}
          style={
            { "--voice": listening ? (hearing.loudness.at(-1) ?? 0) : 0 } as React.CSSProperties
          }
          onKeyDown={onKeyDown}
          {...drag}
        >
          {/* Never leaves, and never moves: the keyboard is always in it. */}
          <form
            ref={setBar}
            className="flex shrink-0 items-start gap-2.5 py-3.5 pr-[11px] pl-4"
            onSubmit={(event) => {
              event.preventDefault();
              submit();
            }}
          >
            {listening && <Listening hearing={hearing} first={first} onSend={send} />}
            {working && (
              <p className={`mr-[38px] text-[16px] ${WORDS}`}>
                <span className="assistant__thinking shrink-0">
                  {words || t("assistant.working")}
                </span>
              </p>
            )}
            <div
              className={
                listening || working
                  ? "sr-only"
                  : `relative min-w-0 flex-1 ${keep && !begun ? "text-text-secondary" : ""}`
              }
            >
              <RequestBox
                box={box}
                text={text}
                most={LIMITS.ASK}
                label={t("assistant.placeholder")}
                onText={(value) => {
                  if (listening || working) return type(value);
                  // The answer stays to be read while the next one is typed.
                  goes.current = false;
                  hush();
                  setPicked(-1);
                  setText(value);
                }}
              />
              {!text && <ExampleRequest />}
            </div>
            {keep && !working && (
              <button
                type="button"
                className="-my-px inline-flex size-7 shrink-0 items-center justify-center rounded-full text-text-muted hover:bg-surface-hover hover:text-text"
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
                  className={`-my-1 ${ROUND} ${GOLD}`}
                  aria-label={t("assistant.send")}
                  title={`${t("assistant.send")} (↵)`}
                >
                  <Icon name="send" className="size-4" />
                </button>
              ) : (
                info?.hears && (
                  <button
                    type="button"
                    // Save is the gold thing to press while it waits.
                    className={`-my-1 ${ROUND} ${step.kind === "change" ? QUIET : GOLD}`}
                    disabled={working}
                    onClick={() => void listen()}
                    aria-label={t("assistant.speak")}
                    title={[t("assistant.speak"), keysOf(keys)].filter(Boolean).join(" · ")}
                  >
                    <Icon name="mic" className="size-4" />
                  </button>
                )
              ))}
          </form>

          <div
            className={`min-h-0 flex-1 overflow-x-hidden overflow-y-auto [scrollbar-width:none] [&::-webkit-scrollbar]:hidden ${up ? "-order-1" : ""}`}
          >
            <div ref={setBody}>
              {keep && !working && (
                <div className="flex flex-col gap-2.5">
                  {[...past, step].map((each, at) => {
                    const now = at === past.length;
                    return (
                      <Part
                        // biome-ignore lint/suspicious/noArrayIndexKey: they only ever get more
                        key={`${at}-${each.kind}`}
                        alone={past.length === 0}
                        say={now && aloud ? say : null}
                        tells={now ? tells : null}
                      >
                        {now && notes}
                        {now ? result(each) : before(each)}
                      </Part>
                    );
                  })}
                  {info?.standIn && (
                    <p className="mt-2 px-4 pb-3 text-[10px] leading-[15px] text-text-muted">
                      {t("assistant.stand-in")}
                    </p>
                  )}
                </div>
              )}
            </div>
          </div>

          <div
            className="flex h-[42px] shrink-0 items-center gap-1.5 border-t border-text/9 px-2 text-text-secondary"
            ref={setFoot}
          >
            {typing && !text && <ReadyRow picked={picked} onPick={askReady} />}
            {listening && (
              <p
                className={`truncate pl-2 ${hearing.deaf ? "font-medium text-accent-mark" : ""}`}
                role={hearing.deaf || hearing.asks ? "alert" : undefined}
              >
                {hearing.asks ? (
                  t("assistant.press-allow")
                ) : hearing.deaf ? (
                  t("assistant.cant-hear")
                ) : (
                  <>
                    {t("assistant.pause-or")} <KeyCap>{KEY_LABELS.enter}</KeyCap>
                  </>
                )}
              </p>
            )}
            {refused && !begun && (
              <p className="truncate pl-2" role="alert">
                {t("assistant.refused")}
              </p>
            )}
            {(working || step.kind === "between") && (
              <p className="truncate pl-2" role="status">
                {t(slow ? "assistant.first-time" : "assistant.working")}
              </p>
            )}
            {speaking && !listening && !setting && (
              <button type="button" className={`${ACT} ${TONES.quiet}`} onClick={hush}>
                <Talking />
                {t("assistant.stop-voice")}
              </button>
            )}
            {!speaking && !begun && !setting && !teaches && info?.hears && answered && (
              <button
                type="button"
                className={`${ACT} ${TONES.quiet}`}
                onClick={() => void listen()}
              >
                <Icon name="mic" className="size-3.5 shrink-0 text-accent-mark" />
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
            <div className={ACTIONS} ref={setActions} hidden={begun} />
            {begun && text.trim() && (
              <div className={ACTIONS}>
                <button type="button" className={`${ACT} ${TONES.main}`} onClick={submit}>
                  {t("assistant.ask-now")}
                  <KeyCap>{KEY_LABELS.enter}</KeyCap>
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
        return (
          <OpenPage
            look={{ kind: "openScreen", route: "/events", asked: true, to_change: false }}
          />
        );
      case "page":
        return (
          <OpenPage
            key={request?.text}
            look={{ kind: "openScreen", route: step.route, asked: true, to_change: false }}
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
    goes.current = false;
    api
      .assistantUndo(step.done.id)
      .then(() => {
        void announcePlansChanged();
        setStep({ kind: "undone", text });
      })
      .catch(() => setStep({ kind: "failed" }));
  }

  /** An answer above the one on screen, or what was done, still to be taken
   * back. */
  function before(step: Step): ReactNode {
    if (step.kind === "page") {
      return (
        <button type="button" className={CHOICE} onClick={() => openPage(step.route)}>
          {t("assistant.open-the-page").replace("{screen}", screenName(step.route, t))}
        </button>
      );
    }
    // Anything it can't answer here, on a page: the step below isn't its to change.
    if (step.kind === "together") {
      return <Together looks={step.looks} onLook={(look) => openPage(pageOf(look))} />;
    }
    if (step.kind === "deed") return <FootPlace value={null}>{result(step)}</FootPlace>;
    if (step.kind !== "done") return result(step);
    const undone: Step = { kind: "undone", text: step.done.undone };
    return (
      <WasDone
        done={step.done}
        onUndone={() => setPast((all) => all.map((each) => (each === step ? undone : each)))}
      />
    );
  }

  function result(step: Step): ReactNode {
    switch (step.kind) {
      case "typing":
      case "listening":
      case "working":
      case "refused":
      case "between":
        return null;
      case "time":
        return <WorldTimeAnswer place={step.place} />;
      case "answer":
        return <AnswerTo look={step.look} />;
      case "together":
        return <Together looks={step.looks} onLook={look} />;
      case "deed":
        return <DeedAnswer deed={step.deed} onSettled={settle} />;
      case "change":
        return (
          <ChangeCard
            change={step.change}
            onCancel={() => void decline()}
            onDone={(done) => {
              hush();
              // The next step comes after this one is on the screen.
              latest.current = { kind: "done", done };
              setStep(latest.current);
              if (aloud) say(done.said);
              void goOn([written(DONE)]);
            }}
          />
        );
      case "done":
        return (
          <div className="flex items-center gap-3" role="status">
            <Icon name="checkmark" className="size-6 shrink-0 text-positive" />
            <div className="min-w-0 flex-1">
              <p className={TITLE}>{step.done.title}</p>
              <p className="text-text-muted truncate">{step.done.about}</p>
            </div>
          </div>
        );
      case "undone":
        return (
          <p className={TITLE} role="status">
            {step.text}
          </p>
        );
      case "page":
        return (
          <Told
            title={t("assistant.on-page").replace("{screen}", screenName(step.route, t))}
            hint={t(step.toChange ? "assistant.on-page-change" : "assistant.on-page-hint")}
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
          ...nameOf(action, settings),
          pick: () => void act(action),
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
          ...nameOf({ kind: "look", look: step.look }, settings),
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
      case "rest":
        return <Told title={t("assistant.rest")} hint={t("assistant.rest-hint")} />;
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

const ACTIONS = "flex min-w-0 flex-1 items-center justify-end gap-1.5 empty:hidden";

/** The step that says which page has what `action` would open. */
function pageStep(action: AssistantAction): Step | null {
  const route = pageFor(action);
  if (!route || action.kind !== "look") return null;
  const toChange = action.look.kind === "openScreen" && action.look.to_change;
  return { kind: "page", route, toChange };
}

/** The page to open, for what isn't answered in this window. */
function pageFor(action: AssistantAction): string | null {
  if (action.kind !== "look") return null;
  const { look } = action;
  if (look.kind === "worldTime" || look.kind === "bill" || isAnswered(look)) return null;
  return pageOf(look);
}

/** What stays on the screen when the next thing comes. */
const STAYS: readonly Step["kind"][] = [
  "answer",
  "deed",
  "time",
  "together",
  "page",
  "noPlan",
  "done",
];

/** How many results a step has to give before the next can come. */
function waitsFor(step: Step): number {
  if (step.kind === "together") return step.looks.length;
  return ["answer", "deed", "time", "page", "noPlan"].includes(step.kind) ? 1 : 0;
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
      <h1 className={TITLE}>{title}</h1>
      {hint && <p className="text-text-muted">{hint}</p>}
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

/** What an action is, on a button that does it. */
function nameOf(action: AssistantAction, words: Words): Pick<Choice, "label" | "note" | "icon"> {
  const { t, language } = words;
  if (action.kind === "do") {
    const { deed } = action;
    // Only a station is ever one of several.
    return deed.kind === "playRadio"
      ? { icon: "play", label: deed.name }
      : {
          icon: "openExternal",
          label: t(deed.kind === "stopwatch" ? "tools.stopwatch" : "tab.radio"),
        };
  }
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
      case "saveNumber":
        return { icon: "notes", label: t("assistant.save-number"), note: change.number.label };
      case "changeSetting":
        return { icon: "settings", label: settingText(change.setting, words).done };
      case "setPriceAlert":
        return {
          icon: "bell",
          label: alertAbout(change.alert, words),
          note: alertText(change.alert, words),
        };
      case "resetStopwatch":
        return { icon: "stopwatch", label: t("assistant.reset-watch") };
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
    case "numbers":
      return { icon: "openExternal", label: t("assistant.your-numbers") };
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
      <h1 className={TITLE}>{t("assistant.unknown-place").replace("{name}", name)}</h1>
      <p className="text-text-muted">{t("assistant.unknown-place-hint")}</p>
      <input
        type="text"
        value={right}
        maxLength={LIMITS.SEARCH}
        // biome-ignore lint/a11y/noAutofocus: this is what the window is asking
        autoFocus
        onFocus={(event) => event.target.select()}
        onChange={(event) => setRight(event.target.value)}
        aria-label={t("assistant.unknown-place-hint")}
        className="mt-2 h-9 w-full rounded-[9px] border border-control-border bg-transparent px-[11px] text-[15px]"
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

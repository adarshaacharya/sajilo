import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { Icon } from "../../shared/components/icon";
import { TABS } from "../../shared/components/tab-bar";
import { useSettings } from "../../shared/context/settings-context";
import { useAssistant } from "../../shared/lib/assistant";
import { api, type DayPlan } from "../../shared/lib/ipc";
import { LIMITS } from "../../shared/lib/limits";
import { announcePlansChanged } from "../../shared/lib/plans-changed";
import { type ClockCity, placesNamed } from "../../shared/lib/world-clock";
import type { AssistantAction } from "../../types/api/AssistantAction";
import type { AssistantPlan } from "../../types/api/AssistantPlan";
import type { NepaliDate } from "../../types/api/NepaliDate";
import { DayAnswer, WorldTimeAnswer } from "./_components/answers";
import { type Choice, Choices } from "./_components/choices";
import { Listening } from "./_components/listening";
import { PlanCard } from "./_components/plan-card";
import { useFitHeight } from "./_lib/use-fit-height";

/** Sent each time the window is brought up again, with whether to listen;
 * see `commands::assistant::show`. */
const SHOWN = "sajilo://assistant-shown";
/** Long enough to read what was saved and reach Undo. */
const SAVED_MS = 6000;
/** A name that fits this many places is asked again rather than listed. */
const MOST_PLACES = 5;

type Step =
  | { kind: "typing" }
  | { kind: "listening" }
  | { kind: "working" }
  | { kind: "time"; place: ClockCity }
  | { kind: "day"; date: NepaliDate }
  | { kind: "confirm"; plan: AssistantPlan }
  | { kind: "saved"; plan: DayPlan; when: string }
  | { kind: "undone" }
  | { kind: "choose"; actions: AssistantAction[] }
  | { kind: "choosePlace"; places: ClockCity[] }
  | { kind: "unknownPlace"; name: string }
  | { kind: "unclear" }
  | { kind: "silent" }
  | { kind: "failed" };

interface Request {
  text: string;
  spoken: boolean;
}

/**
 * The assistant: one request over whatever app is in front, typed or spoken,
 * and what came of it, all in this one window.
 *
 * What was asked always stays on top, one click from being corrected.
 * Questions are answered at once; anything that would save waits for a yes.
 * Typing works at every step: the text box keeps the keyboard even while it
 * is out of sight, so starting to type stops the microphone or begins the
 * next question.
 */
export function AssistantWindow() {
  const { t } = useSettings();
  const info = useAssistant();
  const [step, setStep] = useState<Step>({ kind: "typing" });
  const [request, setRequest] = useState<Request | null>(null);
  const [text, setText] = useState("");
  const [root, setRoot] = useState<HTMLElement | null>(null);
  const box = useRef<HTMLInputElement>(null);
  // Every new request, and closing, makes an answer still on its way stale.
  const turn = useRef(0);
  useFitHeight(root);

  const act = useCallback((action: AssistantAction) => {
    switch (action.kind) {
      case "worldTime": {
        const places = placesNamed(action.place);
        const only = places.length === 1 ? places[0] : undefined;
        if (only) setStep({ kind: "time", place: only });
        else if (places.length > 1 && places.length <= MOST_PLACES)
          setStep({ kind: "choosePlace", places });
        else setStep({ kind: "unknownPlace", name: action.place });
        return;
      }
      case "day":
        return setStep({ kind: "day", date: action.date });
      case "savePlan":
        return setStep({ kind: "confirm", plan: action.plan });
      case "openScreen":
        void api.openScreen(action.route).catch(() => {});
        void api.assistantHide().catch(() => {});
        return;
    }
  }, []);

  const ask = useCallback(
    async (asked: Request) => {
      if (!asked.text.trim()) return;
      const mine = ++turn.current;
      setRequest({ ...asked, text: asked.text.trim() });
      setText("");
      setStep({ kind: "working" });
      try {
        const reply = await api.assistantAsk(asked.text);
        if (mine !== turn.current) return;
        if (reply.kind === "act") act(reply.action);
        else if (reply.kind === "unsure") setStep({ kind: "choose", actions: reply.choices });
        else setStep({ kind: "unclear" });
      } catch {
        if (mine === turn.current) setStep({ kind: "failed" });
      }
    },
    [act],
  );

  const listen = useCallback(async () => {
    const mine = ++turn.current;
    setRequest(null);
    setText("");
    setStep({ kind: "listening" });
    try {
      const heard = await api.assistantListen();
      if (mine !== turn.current) return;
      if (heard.kind === "words") void ask({ text: heard.text, spoken: true });
      else if (heard.kind === "nothing") setStep({ kind: "silent" });
    } catch {
      if (mine === turn.current) setStep({ kind: "failed" });
    }
  }, [ask]);

  /** Back to the text box, empty or holding what was asked to be corrected. */
  const type = useCallback((start = "") => {
    turn.current += 1;
    void api.assistantListenEnd(false).catch(() => {});
    setRequest(null);
    setText(start);
    setStep({ kind: "typing" });
  }, []);

  const close = useCallback(() => {
    turn.current += 1;
    void api.assistantHide().catch(() => {});
  }, []);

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
    if (step.kind !== "confirm" && step.kind !== "unknownPlace") box.current?.focus();
  }, [step]);

  useEffect(() => {
    if (step.kind !== "saved" && step.kind !== "undone") return;
    const timer = window.setTimeout(close, step.kind === "saved" ? SAVED_MS : 1500);
    return () => window.clearTimeout(timer);
  }, [step, close]);

  const choices: Choice[] =
    step.kind === "choose"
      ? [
          ...step.actions.map((action, index) => ({
            id: String(index),
            label: actionLabel(action, t),
            pick: () => act(action),
          })),
          { id: "other", label: t("assistant.something-else"), pick: () => type(request?.text) },
        ]
      : step.kind === "choosePlace"
        ? step.places.map((place) => ({
            id: place.timeZone,
            label: `${place.city}, ${place.region}`,
            pick: () => setStep({ kind: "time", place }),
          }))
        : [];

  const onKeyDown = (event: React.KeyboardEvent) => {
    // A key that confirms a word in a Nepali input method isn't ours.
    if (event.nativeEvent.isComposing || event.defaultPrevented) return;
    if (event.key === "Escape") {
      event.preventDefault();
      close();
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
          <button
            type="button"
            className="assistant__asked"
            onClick={() => type(request.text)}
            title={t("assistant.fix")}
          >
            <Icon
              name={request.spoken ? "mic" : "keyboard"}
              className="size-4 shrink-0 text-accent-mark"
            />
            <span className="assistant__asked-text">{request.text}</span>
            <span className="assistant__fix">
              <Icon name="pencil" className="size-3" />
              {t("assistant.fix")}
            </span>
          </button>
        )}

        <form
          className={typing ? "field-shell assistant__box" : "sr-only"}
          onSubmit={(event) => {
            event.preventDefault();
            void ask({ text, spoken: false });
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
              if (typing) setText(value);
              else type(value);
            }}
            placeholder={t("assistant.placeholder")}
            aria-label={t("assistant.placeholder")}
            className="assistant__input"
          />
          {info?.hears && (
            <button
              type="button"
              tabIndex={typing ? 0 : -1}
              className="assistant__mic"
              onClick={() => void listen()}
              aria-label={t("assistant.speak")}
              title={t("assistant.speak")}
            >
              <Icon name="mic" className="size-4" />
            </button>
          )}
        </form>

        {body()}

        {info?.standIn && <p className="assistant__stand-in">{t("assistant.stand-in")}</p>}
      </div>
    </div>
  );

  function body(): ReactNode {
    switch (step.kind) {
      case "typing":
        return (
          <>
            <Examples onPick={(example) => void ask({ text: example, spoken: false })} />
            <p className="assistant__muted">{t("assistant.typing-hint")}</p>
          </>
        );
      case "listening":
        return (
          <>
            <Listening />
            <p className="assistant__muted">{t("assistant.or-type")}</p>
          </>
        );
      case "working":
        return (
          <p className="assistant__muted assistant__working" role="status">
            {t("assistant.working")}
          </p>
        );
      case "time":
        return (
          <>
            <WorldTimeAnswer place={step.place} />
            <p className="assistant__muted">{t("assistant.ask-more")}</p>
          </>
        );
      case "day":
        return (
          <>
            <DayAnswer date={step.date} />
            <p className="assistant__muted">{t("assistant.ask-more")}</p>
          </>
        );
      case "confirm":
        return (
          <PlanCard
            plan={step.plan}
            onCancel={close}
            onSaved={(plan, when) => {
              void announcePlansChanged();
              setStep({ kind: "saved", plan, when });
            }}
          />
        );
      case "saved":
        return (
          <div className="assistant__saved" role="status">
            <Icon name="checkmark" className="size-4 shrink-0 text-positive" />
            <span className="min-w-0 flex-1 truncate">
              {t("assistant.saved").replace("{when}", step.when)}
            </span>
            <button
              type="button"
              className="assistant__btn"
              onClick={() =>
                api
                  .deletePlan(step.plan.id)
                  .then(() => {
                    void announcePlansChanged();
                    setStep({ kind: "undone" });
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
            {t("assistant.undone")}
          </p>
        );
      case "choose":
        return <Choices title={t("assistant.which")} choices={choices} />;
      case "choosePlace":
        return <Choices title={t("assistant.which-place")} choices={choices} />;
      case "unknownPlace":
        return (
          <UnknownPlace
            key={step.name}
            name={step.name}
            onName={(place) => act({ kind: "worldTime", place })}
            again={again}
          />
        );
      case "unclear":
        return (
          <section aria-live="polite">
            <h1 className="assistant__title">{t("assistant.unclear")}</h1>
            <p className="assistant__muted mt-1 mb-2.5">{t("assistant.unclear-hint")}</p>
            <Examples onPick={(example) => void ask({ text: example, spoken: false })} />
          </section>
        );
      case "silent":
        return (
          <section aria-live="polite">
            <h1 className="assistant__title">{t("assistant.silent")}</h1>
            <p className="assistant__muted mt-1 mb-2.5">{t("assistant.silent-hint")}</p>
            {again}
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

function actionLabel(action: AssistantAction, t: ReturnType<typeof useSettings>["t"]): string {
  switch (action.kind) {
    case "worldTime":
      return t("assistant.time-in").replace("{place}", action.place);
    case "day":
      return t("screen.date-details");
    case "savePlan":
      return t("assistant.save-as-plan").replace("{title}", action.plan.title);
    case "openScreen": {
      const tab = TABS.find((candidate) => candidate.to === action.route);
      return t("assistant.open").replace("{screen}", tab ? t(tab.labelKey) : action.route);
    }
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
          <kbd className="assistant__btn-key">Enter</kbd>
        </button>
        {again}
      </div>
    </form>
  );
}

import { useRef } from "react";
import { useNavigate } from "react-router";
import { Icon, type IconName } from "../../shared/components/icon";
import { useAssistantParts } from "../../shared/lib/assistant";
import { api } from "../../shared/lib/ipc";
import { useMotionEnabled } from "../../shared/lib/motion";
import { digits } from "../../shared/lib/numerals";
import type { AssistantParts } from "../../types/api/AssistantParts";
import { DOWNLOAD_NOTES } from "./_components/download-progress";
import { sizeText } from "./_lib/size-text";
import { useExamples } from "./_lib/use-examples";
import { isBusy } from "./_lib/use-parts";
import { useShow } from "./_lib/use-show";
import { useWords } from "./_lib/use-words";

/** The page with what can be asked, the download, and later its settings. */
const PAGE = "/settings/assistant";

/**
 * Meeting the assistant, on Today: offered once to whoever has Sajilo and not
 * this, then how far the download is, then the first question. Gone for good
 * after that, or once it was hidden; the button in the header stays. It only
 * comes back for a better model that is too large to come by itself.
 */
export function AskBar() {
  const parts = useAssistantParts();
  if (!parts) return null;
  if (parts.offer) return <Offer />;
  if (!parts.first) {
    return parts.update?.step === "waits" && parts.updatesItself && !parts.update.hidden ? (
      <Better mb={parts.update.mb} />
    ) : null;
  }
  if (isBusy(parts)) return <OnItsWay parts={parts} />;
  return parts.have.includes("understands") ? <Ready /> : null;
}

/** The bar itself; its microphone only draws the eye, the words are the
 * button. */
function Bar({
  onPress,
  children,
  aside,
  off,
  icon = "mic",
  className = "",
  ref,
}: {
  onPress: () => void;
  children: React.ReactNode;
  aside?: React.ReactNode;
  off?: boolean;
  icon?: IconName;
  className?: string;
  ref?: React.Ref<HTMLElement>;
}) {
  const { t } = useWords();
  return (
    <section
      ref={ref}
      className={`surface-card ask-bar ${className}`}
      aria-label={t("assistant.name")}
    >
      <button type="button" className="ask-bar__ask" onClick={onPress}>
        {children}
      </button>
      {aside}
      <button
        type="button"
        className={`ask-bar__mic${off ? " is-off" : ""}`}
        onClick={onPress}
        tabIndex={-1}
        aria-hidden="true"
      >
        <Icon name={icon} className="size-4" />
      </button>
    </section>
  );
}

function Offer() {
  const { t } = useWords();
  const navigate = useNavigate();
  const moves = useMotionEnabled();
  const bar = useRef<HTMLElement>(null);
  const show = useShow(useExamples());

  // Goes into the Ask button, which is where it is from now on.
  const hide = () => {
    const decline = () => void api.assistantDecline().catch(() => {});
    const button = document.querySelector(".ask-btn");
    if (!bar.current || !button || !moves) return decline();
    const from = bar.current.getBoundingClientRect();
    const to = button.getBoundingClientRect();
    bar.current.style.transformOrigin = `${to.left + to.width / 2 - from.left}px ${to.top + to.height / 2 - from.top}px`;
    bar.current.classList.add("is-leaving");
    bar.current.animate(
      [
        { transform: "none", opacity: 1 },
        { transform: "scale(0.06)", opacity: 0 },
      ],
      { duration: 380, easing: "cubic-bezier(0.5, 0, 0.7, 0.4)", fill: "forwards" },
    ).onfinish = () => {
      decline();
      button.animate(
        [{ transform: "none" }, { transform: "scale(1.3)" }, { transform: "none" }],
        320,
      );
    };
  };

  return (
    <Bar
      ref={bar}
      onPress={() => navigate(PAGE)}
      aside={
        <button type="button" className="ask-bar__aside" onClick={hide}>
          {t("assistant.hide")}
        </button>
      }
    >
      {show ? (
        <>
          <span className={show.gets ? "ask-bar__rest" : ""}>
            {show.asks}
            {!show.gets && <i className="ask-bar__caret" />}
          </span>
          {show.gets && <span className="ask-bar__gets">{show.gets}</span>}
        </>
      ) : (
        <span className="ask-bar__rest">{t("assistant.ask-anything")}</span>
      )}
    </Bar>
  );
}

function OnItsWay({ parts }: { parts: AssistantParts }) {
  const { t, numerals } = useWords();
  const navigate = useNavigate();
  const types = parts.have.includes("understands");
  return (
    <Bar
      off
      onPress={() => (types ? void api.assistantOpen().catch(() => {}) : navigate(PAGE))}
      aside={
        <>
          <button
            type="button"
            className="ask-bar__aside"
            onClick={() => navigate(PAGE)}
            aria-label={t("assistant.see-download")}
          >
            {digits(parts.percent, numerals)}%
          </button>
          <i className="ask-bar__line" style={{ width: `${parts.percent}%` }} />
        </>
      }
    >
      <span className={types ? "ask-bar__new" : "ask-bar__rest"}>
        {t(
          types
            ? "assistant.can-type"
            : (DOWNLOAD_NOTES[parts.download] ?? "assistant.getting-ready"),
        )}
      </span>
    </Bar>
  );
}

function Better({ mb }: { mb: number }) {
  const { t, numerals } = useWords();
  const navigate = useNavigate();
  return (
    <Bar
      icon="refresh"
      onPress={() => navigate(PAGE)}
      aside={
        <button
          type="button"
          className="ask-bar__aside"
          onClick={() => void api.assistantUpdateHide().catch(() => {})}
        >
          {t("assistant.hide")}
        </button>
      }
    >
      <span className="ask-bar__new">{t("assistant.update-ready")}</span>
      <span className="text-[11px] text-text-muted">{sizeText(mb, numerals)}</span>
    </Bar>
  );
}

/** Leads to the page, not straight to Ask: that is where the keys are shown. */
function Ready() {
  const { t } = useWords();
  const navigate = useNavigate();
  return (
    <Bar onPress={() => navigate(PAGE)}>
      <span className="ask-bar__new">{t("assistant.ask-first")}</span>
    </Bar>
  );
}

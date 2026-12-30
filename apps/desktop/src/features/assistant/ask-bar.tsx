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

const RING =
  "focus-visible:rounded-[9px] focus-visible:outline-2 focus-visible:-outline-offset-3 focus-visible:outline-accent-mark";

/** The bar itself; its microphone only draws the eye, the words are the
 * button. */
function Bar({
  onPress,
  children,
  aside,
  off,
  icon = "mic",
  ref,
}: {
  onPress: () => void;
  children: React.ReactNode;
  aside?: React.ReactNode;
  off?: boolean;
  icon?: IconName;
  ref?: React.Ref<HTMLElement>;
}) {
  const { t } = useWords();
  return (
    <section
      ref={ref}
      className="surface-card relative flex h-[42px] items-center overflow-hidden pr-1"
      aria-label={t("assistant.name")}
    >
      <button
        type="button"
        className={`flex h-full min-w-0 flex-1 items-center gap-2.5 pr-1 pl-[13px] text-left text-[13px] leading-[22px] whitespace-nowrap ${RING}`}
        onClick={onPress}
      >
        {children}
      </button>
      {aside}
      <button
        type="button"
        className={`grid size-[34px] shrink-0 place-items-center rounded-md hover:bg-surface-hover ${off ? "text-text-muted opacity-60" : "text-accent-mark"} ${RING}`}
        onClick={onPress}
        tabIndex={-1}
        aria-hidden="true"
      >
        <Icon name={icon} className="size-4" />
      </button>
    </section>
  );
}

/** The small words beside the microphone: hide it, or how far it is. */
function Aside({
  onPress,
  label,
  children,
}: {
  onPress: () => void;
  label?: string;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      className={`h-full shrink-0 px-2 text-[10px] tabular-nums text-text-muted hover:text-text ${RING}`}
      onClick={onPress}
      aria-label={label}
    >
      {children}
    </button>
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
    const button = document.querySelector("[data-opens-assistant]");
    if (!bar.current || !button || !moves) return decline();
    const from = bar.current.getBoundingClientRect();
    const to = button.getBoundingClientRect();
    bar.current.style.transformOrigin = `${to.left + to.width / 2 - from.left}px ${to.top + to.height / 2 - from.top}px`;
    bar.current.classList.add("z-3", "pointer-events-none");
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
      aside={<Aside onPress={hide}>{t("assistant.hide")}</Aside>}
    >
      {show ? (
        <>
          <span
            className={`truncate transition-colors duration-200 ${show.gets ? "text-text-muted" : ""}`}
          >
            {show.asks}
            {!show.gets && (
              <i className="ml-px inline-block h-[15px] w-[1.5px] bg-text align-[-2px]" />
            )}
          </span>
          {show.gets && (
            <span className="shrink-0 animate-[assistant-rise_300ms_cubic-bezier(0.2,0.8,0.2,1)] font-semibold tabular-nums">
              {show.gets}
            </span>
          )}
        </>
      ) : (
        <span className="truncate text-text-muted">{t("assistant.ask-anything")}</span>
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
          <Aside onPress={() => navigate(PAGE)} label={t("assistant.see-download")}>
            {digits(parts.percent, numerals)}%
          </Aside>
          <i
            className="absolute bottom-0 left-0 h-0.5 bg-text/45 transition-[width] duration-200 ease-linear"
            style={{ width: `${parts.percent}%` }}
          />
        </>
      }
    >
      <span className={`truncate ${types ? "font-medium" : "text-text-muted"}`}>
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
        <Aside onPress={() => void api.assistantUpdateHide().catch(() => {})}>
          {t("assistant.hide")}
        </Aside>
      }
    >
      <span className="truncate font-medium">{t("assistant.update-ready")}</span>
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
      <span className="truncate font-medium">{t("assistant.ask-first")}</span>
    </Bar>
  );
}

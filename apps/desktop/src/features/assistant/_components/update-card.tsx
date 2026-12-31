import { api } from "../../../shared/lib/ipc";
import { digits } from "../../../shared/lib/numerals";
import type { AssistantUpdateStep } from "../../../types/api/AssistantUpdateStep";
import { sizeText } from "../_lib/size-text";
import type { PartsControl } from "../_lib/use-parts";
import { useWords } from "../_lib/use-words";
import { ProgressLine } from "./download-progress";
import { ROW } from "./part-list";
import { QuietButton } from "./quiet-button";

const SAYS = {
  waits: "assistant.update-ready",
  waitsForInternet: "assistant.update-later",
  noSpace: "assistant.update-no-space",
  running: "assistant.update-running",
  trying: "assistant.update-trying",
} as const satisfies Record<AssistantUpdateStep, string>;

/** A better model than the one here: what it is waiting for, or how far it is.
 * The one that is here goes on answering meanwhile. */
export function UpdateCard({ control }: { control: PartsControl }) {
  const { t, numerals } = useWords();
  const { update } = control.parts;
  if (!update) return null;
  const { step, mb, percent } = update;
  const size = sizeText(mb, numerals);
  // Also one that was asked for and lost the internet halfway.
  const goes = step === "running" || percent > 0;
  return (
    <div className="surface-card overflow-hidden">
      <div className={ROW}>
        <span className="min-w-0 flex-1" aria-live="polite">
          {t(goes && step === "waitsForInternet" ? "assistant.offline" : SAYS[step]).replace(
            "{size}",
            size,
          )}
          {(step === "waits" || (step === "waitsForInternet" && !goes)) && (
            <span className="ml-1.5 text-text-muted">{size}</span>
          )}
        </span>
        {goes && step !== "trying" && (
          <>
            <span className="tabular-nums text-text-secondary">{digits(percent, numerals)}%</span>
            <QuietButton onClick={() => void api.assistantUpdateStop().catch(() => {})}>
              {t("assistant.update-stop")}
            </QuietButton>
          </>
        )}
        {!goes && (step === "waits" || step === "waitsForInternet") && (
          <button
            type="button"
            className="settings-btn"
            onClick={() => void api.assistantUpdate().catch(() => {})}
          >
            {t(step === "waits" ? "assistant.get" : "assistant.update-now")}
          </button>
        )}
      </div>
      {goes && step !== "trying" && <ProgressLine percent={percent} moves={step === "running"} />}
    </div>
  );
}

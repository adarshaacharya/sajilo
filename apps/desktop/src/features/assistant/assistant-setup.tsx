import { useState } from "react";
import { useSettings } from "../../shared/context/settings-context";
import { api } from "../../shared/lib/ipc";
import { digits } from "../../shared/lib/numerals";
import { Agree } from "./_components/agree";
import { DOWNLOAD_NOTES, DownloadBar } from "./_components/download-progress";
import { PartList } from "./_components/part-list";
import { Voices } from "./_components/voices";
import { sizeText } from "./_lib/size-text";
import { useExamples } from "./_lib/use-examples";
import { isBusy, type PartsControl } from "./_lib/use-parts";
import { useWords } from "./_lib/use-words";

/**
 * Getting the assistant, on its page in Settings and as a step of the
 * welcome: what can be asked, the one button that downloads it, then how far
 * that is and who should answer. The download goes on whatever is on screen.
 */
export function AssistantSetup({ control }: { control: PartsControl }) {
  const { parts } = control;
  // A second voice shows how far it is on its own row.
  const extra = parts.complete && parts.download === "running";
  return (
    <div className="space-y-2.5">
      {parts.first && <CanAsk />}
      {isBusy(parts)
        ? !extra && <OnItsWay control={control} />
        : !parts.complete && <Offer control={control} />}
      <Voices control={control} />
      {parts.first && <Next control={control} />}
    </div>
  );
}

function CanAsk() {
  const { t } = useSettings();
  const examples = useExamples();
  return (
    <section className="surface-card overflow-hidden">
      <h2 className="assistant-head">{t("assistant.can-ask-title")}</h2>
      <ul>
        {[...examples, { asks: t("assistant.example-plan"), gets: t("assistant.makes-plan") }].map(
          ({ asks, gets }) => (
            <li key={asks} className="assistant-row">
              <span className="min-w-0 flex-1 truncate">{asks}</span>
              <span className="shrink-0 tabular-nums text-text-muted">{gets}</span>
            </li>
          ),
        )}
      </ul>
    </section>
  );
}

function Offer({ control }: { control: PartsControl }) {
  const { t, numerals } = useWords();
  const [open, setOpen] = useState(false);
  const { parts } = control;
  const none = !parts.have.includes("understands");
  if (parts.download === "noSpace")
    return (
      <>
        <p className="assistant-say" role="alert">
          {t("assistant.no-space")}.{" "}
          {t("assistant.no-space-body").replace("{size}", sizeText(parts.shortMb ?? 0, numerals))}
        </p>
        <button type="button" className="assistant-wide is-on" onClick={() => control.get(null)}>
          {t("assistant.try-again")}
        </button>
        {parts.fitsTyping && (
          <button
            type="button"
            className="assistant-quiet"
            onClick={() => control.get("understands")}
          >
            {t("assistant.only-typing")}
          </button>
        )}
      </>
    );
  return (
    <>
      {none && <p className="assistant-say">{t("assistant.talk-body")}</p>}
      <Agree control={control} />
      <button
        type="button"
        className={`assistant-wide${control.agreed ? " is-on" : ""}`}
        onClick={() => control.get(null)}
      >
        {t(none ? "assistant.download" : "assistant.download-rest")}
      </button>
      {none && (
        <button
          type="button"
          className="assistant-quiet"
          aria-expanded={open}
          onClick={() => setOpen(!open)}
        >
          {t(open ? "assistant.fewer-options" : "assistant.more-options")}
        </button>
      )}
      {none && open && (
        <div className="surface-card overflow-hidden">
          <PartList control={control} />
        </div>
      )}
    </>
  );
}

function OnItsWay({ control }: { control: PartsControl }) {
  const { t, numerals } = useWords();
  const { parts } = control;
  const stopped = parts.download === "paused" || parts.download === "failed";
  return (
    <section className="surface-card overflow-hidden">
      <div className="assistant-row">
        <span className="min-w-0 flex-1" aria-live="polite">
          {t(DOWNLOAD_NOTES[parts.download] ?? "assistant.downloading")}
        </span>
        {stopped && (
          <button
            type="button"
            className="assistant-quiet"
            onClick={() => void api.assistantPartsCancel().catch(() => {})}
          >
            {t("assistant.cancel")}
          </button>
        )}
        <button
          type="button"
          className="assistant-quiet"
          onClick={() =>
            void (stopped ? api.assistantPartsResume() : api.assistantPartsPause()).catch(() => {})
          }
        >
          {t(
            parts.download === "failed"
              ? "assistant.try-again"
              : stopped
                ? "assistant.resume"
                : "assistant.pause",
          )}
        </button>
        <span className="shrink-0 tabular-nums text-text-secondary">
          {digits(parts.percent, numerals)}%
        </span>
      </div>
      <DownloadBar parts={parts} />
    </section>
  );
}

/** What comes after the download, said while it runs and when it is done. */
function Next({ control }: { control: PartsControl }) {
  const { t } = useSettings();
  const { parts } = control;
  const types = parts.have.includes("understands");
  if (!types && !isBusy(parts)) return null;
  return (
    <p className="assistant-say">
      {t(
        !isBusy(parts)
          ? "assistant.ready-press-ask"
          : types
            ? "assistant.typing-ready"
            : "assistant.goes-on",
      )}
    </p>
  );
}

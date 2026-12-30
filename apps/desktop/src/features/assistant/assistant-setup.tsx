import { useState } from "react";
import { Icon } from "../../shared/components/icon";
import { useAssistant } from "../../shared/lib/assistant";
import { api } from "../../shared/lib/ipc";
import { digits } from "../../shared/lib/numerals";
import { Agree } from "./_components/agree";
import { DOWNLOAD_NOTES, DownloadBar } from "./_components/download-progress";
import { OwnKeys } from "./_components/own-keys";
import { PartList } from "./_components/part-list";
import { Stage } from "./_components/stage";
import { Voices } from "./_components/voices";
import { sizeText } from "./_lib/size-text";
import { isComing, type PartsControl } from "./_lib/use-parts";
import { useWords } from "./_lib/use-words";

/**
 * Meeting the assistant, on its page in Settings and as a step of the
 * welcome: the thing itself at work, and under it the one step there is right
 * now, which is to download it, to wait for it, or to ask. The download goes
 * on whatever is on screen. `named` is for the welcome: in Settings the name
 * stands above the page already.
 */
export function AssistantSetup({ control, named }: { control: PartsControl; named?: boolean }) {
  const { t } = useWords();
  const { parts } = control;
  const types = parts.have.includes("understands");
  const coming = isComing(parts);
  const ready = types && !coming;
  const [says, more] = ready
    ? (["assistant.ask-first", "assistant.like-these"] as const)
    : named
      ? (["assistant.name", "assistant.tagline"] as const)
      : (["assistant.tagline", "assistant.languages"] as const);
  return (
    <div className="get">
      <div className="get__show">
        <div className="get__say">
          <h2>{t(says)}</h2>
          <p>{t(more)}</p>
        </div>
        <Stage />
      </div>
      {coming ? (
        <OnItsWay control={control} />
      ) : ready ? (
        <Start control={control} />
      ) : (
        <Get control={control} />
      )}
    </div>
  );
}

function Get({ control }: { control: PartsControl }) {
  const { t } = useWords();
  const [open, setOpen] = useState(false);
  if (control.parts.download === "noSpace") return <NoSpace control={control} />;
  return (
    <div>
      {open && (
        <div className="surface-card mb-2 overflow-hidden">
          <PartList control={control} />
        </div>
      )}
      <Agree control={control} />
      <button type="button" className="get__main" onClick={() => control.get(null)}>
        {t("assistant.download")}
      </button>
      <p className="get__note">
        <span>{t("assistant.needed-once")}</span>
        <button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>
          {t(open ? "assistant.fewer-options" : "assistant.more-options")}
        </button>
      </p>
    </div>
  );
}

function NoSpace({ control }: { control: PartsControl }) {
  const { t, numerals } = useWords();
  const { parts } = control;
  return (
    <div>
      <p className="get__alert" role="alert">
        {t("assistant.no-space")}.{" "}
        {t("assistant.no-space-body").replace("{size}", sizeText(parts.shortMb ?? 0, numerals))}
      </p>
      <button type="button" className="get__main" onClick={() => control.get(null)}>
        {t("assistant.try-again")}
      </button>
      {parts.fitsTyping && !parts.have.includes("understands") && (
        <p className="get__note">
          <button type="button" onClick={() => control.get("understands")}>
            {t("assistant.only-typing")}
          </button>
        </p>
      )}
    </div>
  );
}

/** The download, and meanwhile the one thing there is to choose. */
export function OnItsWay({ control }: { control: PartsControl }) {
  const { t, numerals } = useWords();
  const { parts } = control;
  const stopped = parts.download === "paused" || parts.download === "failed";
  return (
    <div>
      <Voices control={control} />
      <div className="get__wait">
        <span className="min-w-0 flex-1" aria-live="polite">
          {t(DOWNLOAD_NOTES[parts.download] ?? "assistant.getting-it")}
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
        <b>{digits(parts.percent, numerals)}%</b>
      </div>
      <DownloadBar parts={parts} />
      <p className="get__note">
        {t(
          parts.have.includes("understands") && !parts.complete
            ? "assistant.typing-ready"
            : "assistant.goes-on",
        )}
      </p>
    </div>
  );
}

/** It is here: how to open it from anywhere, and the first question. */
function Start({ control }: { control: PartsControl }) {
  const { t } = useWords();
  const hears = useAssistant()?.hears ?? false;
  return (
    <div>
      <OwnKeys />
      <button
        type="button"
        className="get__main"
        onClick={() => void api.assistantOpen(hears).catch(() => {})}
      >
        {hears && <Icon name="mic" className="size-4" />}
        {t("assistant.start-asking")}
      </button>
      <TheRest control={control} />
    </div>
  );
}

/** Hearing or a voice that was left out, or didn't fit. */
export function TheRest({ control }: { control: PartsControl }) {
  const { t } = useWords();
  const { parts } = control;
  if (parts.complete || isComing(parts)) return null;
  if (parts.download === "noSpace") return <NoSpace control={control} />;
  return (
    <p className="get__note">
      <button type="button" onClick={() => control.get(null)}>
        {t("assistant.download-rest")}
      </button>
    </p>
  );
}

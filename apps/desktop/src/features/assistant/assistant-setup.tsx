import { useState } from "react";
import { Icon } from "../../shared/components/icon";
import { useAssistant } from "../../shared/lib/assistant";
import { api } from "../../shared/lib/ipc";
import { digits } from "../../shared/lib/numerals";
import { Agree } from "./_components/agree";
import { DOWNLOAD_NOTES, ProgressLine } from "./_components/download-progress";
import { Note, NoteButton, RINGS } from "./_components/note";
import { OwnKeys } from "./_components/own-keys";
import { PartList } from "./_components/part-list";
import { QuietButton } from "./_components/quiet-button";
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
    <div className={`flex min-h-full flex-col ${RINGS}`}>
      {/* The welcome has less room, with its own dots above and buttons below. */}
      <div className={`my-auto ${named ? "pb-2" : "pt-2 pb-[18px]"}`}>
        <div className="mb-4 text-center">
          <h2 className="text-[19px] leading-7 font-semibold tracking-[-0.01em]">{t(says)}</h2>
          <p className="mt-0.5 text-[13px] leading-5 text-text-secondary">{t(more)}</p>
        </div>
        <Stage low={named} />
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

/** The one thing to press. */
function MainButton(props: React.ComponentProps<"button">) {
  return (
    <button
      type="button"
      {...props}
      className="flex min-h-[42px] w-full items-center justify-center gap-2 rounded-[11px] bg-text text-[14px] font-semibold text-canvas transition-opacity duration-120 hover:opacity-88"
    />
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
      <MainButton onClick={() => control.get(null)}>{t("assistant.download")}</MainButton>
      <Note>
        <span>{t("assistant.needed-once")}</span>
        <NoteButton aria-expanded={open} onClick={() => setOpen(!open)}>
          {t(open ? "assistant.fewer-options" : "assistant.more-options")}
        </NoteButton>
      </Note>
    </div>
  );
}

function NoSpace({ control }: { control: PartsControl }) {
  const { t, numerals } = useWords();
  const { parts } = control;
  return (
    <div>
      <p className="mb-2.5 text-center text-[12px] leading-[19px]" role="alert">
        {t("assistant.no-space")}.{" "}
        {t("assistant.no-space-body").replace("{size}", sizeText(parts.shortMb ?? 0, numerals))}
      </p>
      <MainButton onClick={() => control.get(null)}>{t("assistant.try-again")}</MainButton>
      {parts.fitsTyping && !parts.have.includes("understands") && (
        <Note>
          <NoteButton onClick={() => control.get("understands")}>
            {t("assistant.only-typing")}
          </NoteButton>
        </Note>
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
      <div className="flex min-h-[30px] items-center gap-1.5 text-[13px]">
        <span className="min-w-0 flex-1" aria-live="polite">
          {t(DOWNLOAD_NOTES[parts.download] ?? "assistant.getting-it")}
        </span>
        {stopped && (
          <QuietButton onClick={() => void api.assistantPartsCancel().catch(() => {})}>
            {t("assistant.cancel")}
          </QuietButton>
        )}
        <QuietButton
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
        </QuietButton>
        <b className="min-w-[34px] text-right font-semibold tabular-nums">
          {digits(parts.percent, numerals)}%
        </b>
      </div>
      <ProgressLine
        label={t("assistant.downloads")}
        percent={parts.percent}
        moves={parts.download === "running"}
        thick
      />
      <Note>
        {t(
          parts.have.includes("understands") && !parts.complete
            ? "assistant.typing-ready"
            : "assistant.goes-on",
        )}
      </Note>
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
      <MainButton onClick={() => void api.assistantOpen(hears).catch(() => {})}>
        {hears && <Icon name="mic" className="size-4" />}
        {t("assistant.start-asking")}
      </MainButton>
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
    <Note>
      <NoteButton onClick={() => control.get(null)}>{t("assistant.download-rest")}</NoteButton>
    </Note>
  );
}

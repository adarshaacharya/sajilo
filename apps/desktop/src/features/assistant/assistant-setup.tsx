import { motion } from "motion/react";
import { useState } from "react";
import { Icon } from "../../shared/components/icon";
import { useAssistant } from "../../shared/lib/assistant";
import { api } from "../../shared/lib/ipc";
import { spring, useMotionEnabled } from "../../shared/lib/motion";
import { digits } from "../../shared/lib/numerals";
import type { AssistantPart } from "../../types/api/AssistantPart";
import {
  type Abilities,
  AbilityChoice,
  EVERYTHING,
  partFor,
  sizeFor,
} from "./_components/abilities";
import { Agree } from "./_components/agree";
import { DOWNLOAD_NOTES, ProgressLine } from "./_components/download-progress";
import { Note, NoteButton, RINGS } from "./_components/note";
import { OwnKeys } from "./_components/own-keys";
import { PoweredBy } from "./_components/powered-by";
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
  const moves = useMotionEnabled();
  const [abilities, setAbilities] = useState(EVERYTHING);
  const [choosing, setChoosing] = useState(false);
  const types = parts.have.includes("understands");
  const coming = isComing(parts);
  const refused = parts.download === "noSpace" || parts.download === "cantRun";
  const chooses = choosing && !types && !coming && !refused;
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
        {/* In the same room, so that nothing moves and nothing scrolls. */}
        {chooses ? (
          <motion.div
            initial={moves ? { opacity: 0, y: 8 } : false}
            animate={{ opacity: 1, y: 0 }}
            transition={spring.gentle}
            className="flex min-h-44 flex-col justify-center"
          >
            <AbilityChoice abilities={abilities} onChange={setAbilities} />
          </motion.div>
        ) : (
          <Stage />
        )}
      </div>
      {coming ? (
        <OnItsWay control={control} />
      ) : ready ? (
        <Start control={control} />
      ) : (
        <Get control={control} abilities={abilities} choosing={choosing} onChoosing={setChoosing} />
      )}
      <PoweredBy />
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

function Get({
  control,
  abilities,
  choosing,
  onChoosing,
}: {
  control: PartsControl;
  abilities: Abilities;
  choosing: boolean;
  onChoosing: (choosing: boolean) => void;
}) {
  const { t, numerals } = useWords();
  const part = partFor(abilities);
  const size = sizeFor(abilities, control.parts.toGet);
  if (control.parts.download === "noSpace") return <NoSpace control={control} part={part} />;
  if (control.parts.download === "cantRun") return <CantRun control={control} part={part} />;
  return (
    <div>
      <Agree />
      <MainButton onClick={() => control.get(part, true)}>{t("assistant.download")}</MainButton>
      <Note>
        {size !== null && (
          <span aria-live="polite">
            {t("assistant.about-size").replace("{size}", sizeText(size, numerals))}
          </span>
        )}
        <NoteButton aria-expanded={choosing} onClick={() => onChoosing(!choosing)}>
          {t(choosing ? "assistant.options-done" : "assistant.more-options")}
        </NoteButton>
      </Note>
    </div>
  );
}

/** Its programs don't start here. */
function CantRun({ control, part }: { control: PartsControl; part: AssistantPart | null }) {
  const { t } = useWords();
  const some = control.parts.have.includes("understands");
  return (
    <div>
      <p className="mb-2.5 text-center text-[12px] leading-[19px]" role="alert">
        {t(some ? "assistant.cant-run-rest" : "assistant.cant-run")} {t("assistant.cant-run-needs")}
      </p>
      <MainButton onClick={() => control.get(part)}>{t("assistant.try-again")}</MainButton>
    </div>
  );
}

function NoSpace({ control, part }: { control: PartsControl; part: AssistantPart | null }) {
  const { t, numerals } = useWords();
  const { parts } = control;
  return (
    <div>
      <p className="mb-2.5 text-center text-[12px] leading-[19px]" role="alert">
        {t("assistant.no-space")}.{" "}
        {t("assistant.no-space-body").replace(
          "{size}",
          sizeText(parts.shortMb ?? 0, numerals, Math.ceil),
        )}
      </p>
      <MainButton onClick={() => control.get(part)}>{t("assistant.try-again")}</MainButton>
      {part !== "understands" && parts.fitsTyping && !parts.have.includes("understands") && (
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
  if (parts.download === "noSpace") return <NoSpace control={control} part={null} />;
  if (parts.download === "cantRun") return <CantRun control={control} part={null} />;
  return (
    <Note>
      <NoteButton onClick={() => control.get(null)}>{t("assistant.download-rest")}</NoteButton>
    </Note>
  );
}

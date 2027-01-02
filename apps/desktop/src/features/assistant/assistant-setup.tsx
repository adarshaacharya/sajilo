import { motion } from "motion/react";
import { type ReactNode, useState } from "react";
import { createPortal } from "react-dom";
import { Icon, type IconName } from "../../shared/components/icon";
import { useAssistant } from "../../shared/lib/assistant";
import { api } from "../../shared/lib/ipc";
import { spring, useMotionEnabled } from "../../shared/lib/motion";
import { digits } from "../../shared/lib/numerals";
import { isLinux, isWindows } from "../../shared/lib/platform";
import type { AssistantDownload } from "../../types/api/AssistantDownload";
import type { AssistantPart } from "../../types/api/AssistantPart";
import {
  type Abilities,
  AbilityChoice,
  EVERYTHING,
  partFor,
  sizeFor,
} from "./_components/abilities";
import { Agree } from "./_components/agree";
import { ProgressLine } from "./_components/download-progress";
import { Note, NoteButton, RINGS } from "./_components/note";
import { OwnKeys } from "./_components/own-keys";
import { PoweredBy } from "./_components/powered-by";
import { Stage } from "./_components/stage";
import { Voices } from "./_components/voices";
import { sizeText } from "./_lib/size-text";
import { isComing, isToGet, type PartsControl } from "./_lib/use-parts";
import { useWords } from "./_lib/use-words";

/**
 * Meeting the assistant, on its page in Settings and as a step of the
 * welcome: the thing itself at work, and under it the one step there is right
 * now, which is to download it, to wait for it, or to ask. The download goes
 * on whatever is on screen. `welcome` is for the step there: it says the name,
 * which in Settings stands above the page already, and its download goes in
 * the welcome's own foot, where the button to press is on every step.
 */
export function AssistantSetup({ control, welcome }: { control: PartsControl; welcome?: Welcome }) {
  const { t } = useWords();
  const { parts } = control;
  const moves = useMotionEnabled();
  const [abilities, setAbilities] = useState(EVERYTHING);
  const [choosing, setChoosing] = useState(false);
  const coming = isComing(parts);
  const refused = parts.download === "noSpace" || parts.download === "cantRun";
  const chooses = choosing && isToGet(parts) && !refused;
  const ready = !coming && !isToGet(parts);
  const [says, more] = ready
    ? (["assistant.ask-first", null] as const)
    : welcome
      ? (["assistant.name", "assistant.tagline"] as const)
      : (["assistant.tagline", "assistant.languages"] as const);
  return (
    <div className={`flex min-h-full grow flex-col ${RINGS}`}>
      {/* The welcome has less room, with its own dots above and buttons below. */}
      <div className={`my-auto ${welcome ? "pb-2" : "pt-2 pb-[18px]"}`}>
        <div className="mb-4 text-center">
          <h2 className="text-[19px] leading-7 font-semibold tracking-[-0.01em]">{t(says)}</h2>
          {more && <p className="mt-0.5 text-[13px] leading-5 text-text-secondary">{t(more)}</p>}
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
        <Get
          control={control}
          abilities={abilities}
          choosing={choosing}
          onChoosing={setChoosing}
          welcome={welcome}
        />
      )}
      <PoweredBy />
    </div>
  );
}

/** Where the welcome's buttons go; not there yet while it is being put up. */
interface Welcome {
  foot: HTMLElement | null;
}

/** The buttons of this step: here, or in the foot of the welcome. */
function Buttons({ welcome, children }: { welcome?: Welcome; children: ReactNode }) {
  if (welcome) return welcome.foot && createPortal(children, welcome.foot);
  return <div className="flex gap-2">{children}</div>;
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
  welcome,
}: {
  control: PartsControl;
  abilities: Abilities;
  choosing: boolean;
  onChoosing: (choosing: boolean) => void;
  welcome?: Welcome;
}) {
  const { t, numerals } = useWords();
  const part = partFor(abilities);
  const size = sizeFor(abilities, control.parts.toGet);
  if (control.parts.download === "noSpace") {
    return <NoSpace control={control} part={part} welcome={welcome} />;
  }
  if (control.parts.download === "cantRun") {
    return <CantRun control={control} part={part} welcome={welcome} />;
  }
  const options = t(choosing ? "assistant.options-done" : "assistant.more-options");
  return (
    <div>
      <Buttons welcome={welcome}>
        <MainButton onClick={() => control.get(part, true)}>
          {/* The foot has less room, and the name is above it. */}
          {t(welcome ? "assistant.download-short" : "assistant.download")}
          {size !== null && (
            <span className="text-[12px] font-medium tabular-nums opacity-60">
              {sizeText(size, numerals)}
            </span>
          )}
        </MainButton>
        <button
          type="button"
          aria-expanded={choosing}
          aria-label={options}
          title={options}
          onClick={() => onChoosing(!choosing)}
          className={`grid size-[42px] shrink-0 place-items-center rounded-[11px] inset-ring inset-ring-border hover:bg-surface-hover ${choosing ? "bg-surface-hover text-text" : "text-text-secondary"}`}
        >
          <Icon name={choosing ? "checkmark" : "sliders"} className="size-4" />
        </button>
      </Buttons>
      <Agree />
    </div>
  );
}

const NEEDS = isWindows ? "Windows 10 (2004)" : isLinux ? "Ubuntu 22.04" : "macOS 13.3";

interface Refused {
  control: PartsControl;
  part: AssistantPart | null;
  welcome?: Welcome;
}

/** Its programs don't start here. */
function CantRun({ control, part, welcome }: Refused) {
  const { t } = useWords();
  const some = control.parts.have.includes("understands");
  return (
    <div>
      <p className="mb-2.5 text-center text-[12px] leading-[19px]" role="alert">
        {t(some ? "assistant.cant-run-rest" : "assistant.cant-run")}{" "}
        {t("assistant.cant-run-needs").replace("{system}", NEEDS)}
      </p>
      <Buttons welcome={welcome}>
        <MainButton onClick={() => control.get(part)}>{t("assistant.try-again")}</MainButton>
      </Buttons>
    </div>
  );
}

function NoSpace({ control, part, welcome }: Refused) {
  const { t, numerals } = useWords();
  const { parts } = control;
  return (
    <div>
      <p className="mb-2.5 text-center text-[12px] leading-[19px]" role="alert">
        {t("assistant.no-space-body").replace(
          "{size}",
          sizeText(parts.shortMb ?? 0, numerals, Math.ceil),
        )}
      </p>
      <Buttons welcome={welcome}>
        <MainButton onClick={() => control.get(part)}>{t("assistant.try-again")}</MainButton>
      </Buttons>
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

/** What is said beside the bar: one thing, and only what isn't seen from it. */
const SAYS = {
  paused: "assistant.paused-short",
  failed: "assistant.stopped",
  offline: "assistant.offline",
} as const satisfies Partial<Record<AssistantDownload, string>>;

/** The download, and meanwhile the one thing there is to choose. */
export function OnItsWay({ control }: { control: PartsControl }) {
  const { t, numerals } = useWords();
  const { parts } = control;
  const { download } = parts;
  const says =
    download === "paused" || download === "failed" || download === "offline"
      ? SAYS[download]
      : parts.have.includes("understands") && !parts.complete
        ? "assistant.can-type"
        : "assistant.downloading";
  const stopped = download === "paused" || download === "failed";
  const goOn = () => void api.assistantPartsResume().catch(() => {});
  return (
    <div>
      <Voices control={control} />
      <div className="mb-1 flex min-h-[30px] items-center gap-1 text-[13px]">
        <span className="min-w-0 flex-1" aria-live="polite">
          {t(says)}
        </span>
        {download === "failed" && (
          <button type="button" className="settings-btn mr-1.5" onClick={goOn}>
            {t("assistant.try-again")}
          </button>
        )}
        <b className="mr-1 font-semibold tabular-nums">{digits(parts.percent, numerals)}%</b>
        {download === "paused" && (
          <SmallButton icon="play" label={t("assistant.resume")} onClick={goOn} />
        )}
        {stopped ? (
          <SmallButton
            icon="close"
            label={t("assistant.cancel")}
            onClick={() => void api.assistantPartsCancel().catch(() => {})}
          />
        ) : (
          <SmallButton
            icon="pause"
            label={t("assistant.pause")}
            onClick={() => void api.assistantPartsPause().catch(() => {})}
          />
        )}
      </div>
      <ProgressLine
        label={t("assistant.downloads")}
        percent={parts.percent}
        moves={download === "running"}
        thick
      />
    </div>
  );
}

/** A mark to press, with its name for whoever points at it or can't see it. */
function SmallButton({
  icon,
  label,
  onClick,
}: {
  icon: IconName;
  label: string;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      onClick={onClick}
      className="grid size-7 shrink-0 place-items-center rounded-md text-text-secondary last:-mr-1.5 hover:bg-surface-hover hover:text-text"
    >
      <Icon name={icon} className="size-3" />
    </button>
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

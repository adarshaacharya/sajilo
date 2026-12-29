import { type ReactNode, useState } from "react";
import { Icon, type IconName } from "../../shared/components/icon";
import { useSettings } from "../../shared/context/settings-context";
import { api } from "../../shared/lib/ipc";
import { digits } from "../../shared/lib/numerals";
import { Agree } from "./_components/agree";
import { DownloadBar, useDownloadNote } from "./_components/download-progress";
import { PartList } from "./_components/part-list";
import { sizeText } from "./_lib/size-text";
import { isBusy, type PartsControl, useParts } from "./_lib/use-parts";

/**
 * The welcome's offer to download the assistant: one button for all of it,
 * then how far it is, then a first try. "Not now" is always there, and the
 * same things stay in Settings.
 */
export function AssistantSetup({ onNext }: { onNext: () => void }) {
  const control = useParts();
  if (!control) return null;
  const { parts } = control;
  const busy = isBusy(parts);
  if (parts.have.includes("understands") && (!busy || parts.complete))
    return <TryIt hears={parts.have.includes("hears")} onNext={onNext} />;
  if (busy) return <Downloading control={control} onNext={onNext} />;
  if (parts.download === "noSpace") return <NoSpace control={control} onNext={onNext} />;
  return <Offer control={control} onNext={onNext} />;
}

interface StepProps {
  control: PartsControl;
  onNext: () => void;
}

/** What it says in the middle, what can be pressed at the bottom. */
function Page({ children, actions }: { children: ReactNode; actions: ReactNode }) {
  return (
    <div className="assistant-setup">
      <div className="assistant-setup__middle">{children}</div>
      <div className="flex flex-col gap-2">{actions}</div>
    </div>
  );
}

function Badge({ icon }: { icon: IconName }) {
  return (
    <span className="assistant-setup__badge" aria-hidden="true">
      <Icon name={icon} className="size-8" />
    </span>
  );
}

function Offer({ control, onNext }: StepProps) {
  const { t } = useSettings();
  const [open, setOpen] = useState(false);
  return (
    <Page
      actions={
        <>
          <Agree control={control} />
          <button
            type="button"
            className={`assistant-wide${control.agreed ? " assistant-wide--main" : ""}`}
            onClick={() => control.get(null)}
          >
            {t("assistant.download")}
          </button>
          <div className="flex justify-between">
            <button
              type="button"
              className="assistant-quiet"
              aria-expanded={open}
              onClick={() => setOpen(!open)}
            >
              {t(open ? "assistant.fewer-options" : "assistant.more-options")}
            </button>
            <button type="button" className="assistant-quiet" onClick={onNext}>
              {t("assistant.not-now")}
            </button>
          </div>
        </>
      }
    >
      {!open && <Badge icon="mic" />}
      <h2 className="assistant-setup__title">{t("assistant.talk")}</h2>
      {open ? (
        <>
          <div className="assistant-parts">
            <PartList control={control} />
          </div>
          <p className="text-[13px] text-text-muted">{t("assistant.needs-first")}</p>
        </>
      ) : (
        <p className="assistant-setup__text">{t("assistant.talk-body")}</p>
      )}
    </Page>
  );
}

function NoSpace({ control, onNext }: StepProps) {
  const { t, numerals } = useSettings();
  const { shortMb, fitsTyping } = control.parts;
  return (
    <Page
      actions={
        <>
          <button
            type="button"
            className="assistant-wide assistant-wide--main"
            onClick={() => control.get(null)}
          >
            {t("assistant.try-again")}
          </button>
          <div className="flex justify-between">
            {fitsTyping && (
              <button
                type="button"
                className="assistant-quiet"
                onClick={() => control.get("understands")}
              >
                {t("assistant.only-typing")}
              </button>
            )}
            <button type="button" className="assistant-quiet ml-auto" onClick={onNext}>
              {t("assistant.not-now")}
            </button>
          </div>
        </>
      }
    >
      <h2 className="assistant-setup__title">{t("assistant.no-space")}</h2>
      <p className="assistant-setup__text">
        {t("assistant.no-space-body").replace("{size}", sizeText(shortMb ?? 0, numerals))}
      </p>
    </Page>
  );
}

function Downloading({ control, onNext }: StepProps) {
  const { t, numerals } = useSettings();
  const { parts } = control;
  const note = useDownloadNote(parts);
  const stopped = parts.download === "paused" || parts.download === "failed";
  return (
    <Page
      actions={
        stopped ? (
          <>
            <button
              type="button"
              className="assistant-wide assistant-wide--main"
              onClick={() => void api.assistantPartsResume().catch(() => {})}
            >
              {t(parts.download === "failed" ? "assistant.try-again" : "assistant.resume")}
            </button>
            <div className="flex justify-between">
              <button
                type="button"
                className="assistant-quiet"
                onClick={() => void api.assistantPartsCancel().catch(() => {})}
              >
                {t("assistant.cancel-download")}
              </button>
              <button type="button" className="assistant-quiet" onClick={onNext}>
                {t("assistant.not-now")}
              </button>
            </div>
          </>
        ) : (
          <>
            <button type="button" className="assistant-wide assistant-wide--main" onClick={onNext}>
              {t("assistant.continue")}
            </button>
            <button
              type="button"
              className="assistant-quiet self-center"
              onClick={() => void api.assistantPartsPause().catch(() => {})}
            >
              {t("assistant.pause")}
            </button>
          </>
        )
      }
    >
      <p className="text-[48px] font-semibold leading-[56px] tabular-nums">
        {digits(parts.percent, numerals)}%
      </p>
      <DownloadBar parts={parts} />
      <p className="assistant-setup__text" aria-live="polite">
        {note}
      </p>
    </Page>
  );
}

function TryIt({ hears, onNext }: { hears: boolean; onNext: () => void }) {
  const { t } = useSettings();
  return (
    <Page
      actions={
        <button type="button" className="assistant-wide assistant-wide--main" onClick={onNext}>
          {t("assistant.done")}
        </button>
      }
    >
      <button
        type="button"
        className="assistant-setup__badge assistant-setup__badge--press"
        aria-label={t(hears ? "assistant.press-and-speak" : "assistant.ask")}
        onClick={() => void api.assistantOpen(hears).catch(() => {})}
      >
        <Icon name={hears ? "mic" : "ask"} className="size-10" />
      </button>
      <h2 className="assistant-setup__title">
        {t(hears ? "assistant.press-and-speak" : "assistant.ready-to-type")}
      </h2>
      <p className="assistant-setup__text">
        {hears
          ? t("assistant.say-this").replace("{example}", t("assistant.example-spoken"))
          : t("assistant.press-ask")}
      </p>
    </Page>
  );
}

import { useCallback, useRef, useState } from "react";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { announcePlansChanged } from "../../../shared/lib/plans-changed";
import type { AssistantChange } from "../../../types/api/AssistantChange";
import type { AssistantYes } from "../../../types/api/AssistantYes";
import { MoveCard } from "./move-card";
import { PlanCard } from "./plan-card";

/** What was done, in words, and what taking it back comes to. */
export interface Done {
  title: string;
  about: string;
  /** The same, aloud. */
  said: string;
  undone: string;
}

/** The user's yes, and how to say what it did. */
export type SayYes = (yes: AssistantYes, done: Done) => void;

/**
 * The card every change is shown on before it is made. This is the only place
 * in the window that carries one out, and the shell carries out only what it
 * offered, once; see `assistant::gate`.
 */
export function ChangeCard({
  change,
  onDone,
  onCancel,
}: {
  change: AssistantChange;
  onDone: (done: Done) => void;
  onCancel: () => void;
}) {
  const { t } = useSettings();
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState(false);
  // State is a render late for the second click of a double click.
  const sent = useRef(false);

  const say: SayYes = useCallback(
    async (yes, done) => {
      if (sent.current) return;
      sent.current = true;
      setBusy(true);
      setFailed(false);
      try {
        await api.assistantConfirm(yes);
        void announcePlansChanged();
        onDone(done);
      } catch {
        sent.current = false;
        setBusy(false);
        setFailed(true);
      }
    },
    [onDone],
  );

  return (
    <>
      {change.kind === "savePlan" ? (
        <PlanCard
          plan={change.plan}
          check={change.check}
          busy={busy}
          onYes={say}
          onCancel={onCancel}
        />
      ) : (
        <MoveCard moving={change.moving} busy={busy} onYes={say} />
      )}
      {failed && (
        <p role="alert" className="assistant__note text-negative">
          {t("assistant.not-saved")}
        </p>
      )}
    </>
  );
}

import { useCallback, useRef, useState } from "react";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { announcePlansChanged } from "../../../shared/lib/plans-changed";
import type { AssistantChange } from "../../../types/api/AssistantChange";
import type { AssistantYes } from "../../../types/api/AssistantYes";
import { AlertCard, ResetCard } from "./alert-card";
import { BillCard } from "./bill-card";
import { MoveCard } from "./move-card";
import { NoteCard } from "./note-card";
import { NumberCard } from "./number-card";
import { PlanCard } from "./plan-card";
import { SavedCard } from "./saved-card";
import { SettingCard } from "./setting-card";
import { WaterCard } from "./water";

/** What was done, in words, and what taking it back comes to. */
export interface Done {
  /** Which change it was, to take back that one. */
  id: number;
  title: string;
  about: string;
  /** The same, aloud. */
  said: string;
  undone: string;
}

/** The user's yes, and how to say what it did. */
export type SayYes = (yes: AssistantYes, done: Omit<Done, "id">) => void;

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
        const id = await api.assistantConfirm(yes);
        void announcePlansChanged();
        onDone({ ...done, id });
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
      {failed && (
        <p role="alert" className="mb-2 text-negative">
          {t("assistant.not-saved")}
        </p>
      )}
      {card()}
    </>
  );
  function card() {
    const answers = { busy, onYes: say, onCancel };
    switch (change.kind) {
      case "savePlan":
        return <PlanCard plan={change.plan} check={change.check} {...answers} />;
      case "movePlan":
        return <MoveCard moving={change.moving} busy={busy} onYes={say} />;
      case "removePlan":
      case "tickPlan":
        return <SavedCard plan={change.plan} removes={change.kind === "removePlan"} {...answers} />;
      case "addNote":
        return <NoteCard change={change} {...answers} />;
      case "payBill":
        return <BillCard bill={change.bill} {...answers} />;
      case "logWater":
        return <WaterCard glasses={change.glasses} ml={change.ml} {...answers} />;
      case "saveNumber":
        return <NumberCard change={change} {...answers} />;
      case "changeSetting":
        return <SettingCard change={change} {...answers} />;
      case "setPriceAlert":
        return <AlertCard alert={change.alert} check={change.check} {...answers} />;
      case "resetStopwatch":
        return <ResetCard {...answers} />;
    }
  }
}

import { useState } from "react";
import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { announcePlansChanged } from "../../../shared/lib/plans-changed";
import type { Done } from "./change-card";
import { ACT, TONES } from "./styles";

/** A change made earlier in the same request, on one line. */
export function WasDone({ done, onUndone }: { done: Done; onUndone: () => void }) {
  const { t } = useSettings();
  const [failed, setFailed] = useState(false);
  const undo = () =>
    api
      .assistantUndo(done.id)
      .then(() => {
        void announcePlansChanged();
        onUndone();
      })
      .catch(() => setFailed(true));
  return (
    <div className="flex items-center gap-2 text-[12px] text-text-secondary">
      <Icon name="checkmark" className="size-4 shrink-0 text-positive" />
      <span className="min-w-0 flex-1 truncate">
        {done.title} · {done.about}
      </span>
      <button type="button" className={`${ACT} ${TONES.quiet}`} onClick={undo} disabled={failed}>
        {t(failed ? "assistant.failed" : "notes.undo")}
      </button>
    </div>
  );
}

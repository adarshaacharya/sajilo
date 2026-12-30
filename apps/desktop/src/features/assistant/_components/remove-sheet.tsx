import { useState } from "react";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import type { AssistantPart } from "../../../types/api/AssistantPart";
import type { AssistantParts } from "../../../types/api/AssistantParts";
import { Sheet } from "./sheet";

/** One part, or all of them. */
export type Removing = AssistantPart | "everything";

function words(removing: Removing, parts: AssistantParts) {
  const both = parts.have.includes("manVoice") && parts.have.includes("womanVoice");
  switch (removing) {
    case "everything":
      return ["assistant.remove-all-ask", "assistant.remove-all-body"] as const;
    case "understands":
      return ["assistant.remove-all-ask", "assistant.remove-first-body"] as const;
    case "hears":
      return ["assistant.remove-hearing-ask", "assistant.remove-hearing-body"] as const;
    case "manVoice":
    case "womanVoice":
      if (!both) return ["assistant.remove-voice-ask", "assistant.remove-voice-body"] as const;
      return [
        removing === "manVoice" ? "assistant.remove-man-ask" : "assistant.remove-woman-ask",
        "assistant.download-again",
      ] as const;
  }
}

/** Asks before anything is removed, and says what stops working. */
export function RemoveSheet({
  parts,
  removing,
  onClose,
}: {
  parts: AssistantParts;
  removing: Removing;
  onClose: () => void;
}) {
  const { t } = useSettings();
  const [failed, setFailed] = useState(false);
  const [title, body] = words(removing, parts);

  const remove = () => {
    // Nothing works without understanding, so removing it removes all.
    api
      .assistantPartsRemove(removing === "everything" ? "understands" : removing)
      .then(onClose)
      .catch(() => setFailed(true));
  };

  return (
    <Sheet
      title={t(title)}
      onClose={onClose}
      action={{ label: t("assistant.remove"), onPress: remove }}
    >
      {t(failed ? "assistant.failed" : body)}
    </Sheet>
  );
}

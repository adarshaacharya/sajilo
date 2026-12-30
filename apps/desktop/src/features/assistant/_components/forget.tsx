import { useCallback, useState } from "react";
import { useSWRConfig } from "swr";
import { useSettings } from "../../../shared/context/settings-context";
import { api } from "../../../shared/lib/ipc";
import { Sheet } from "./sheet";

const SAYS = {
  asks: "assistant.forget-body",
  works: "assistant.forget-body",
  done: "assistant.forgotten",
  later: "assistant.forgotten-later",
  failed: "assistant.failed",
} as const;

/** Deletes what this computer sent of the questions asked, here and on the
 * server. */
export function Forget() {
  const { t } = useSettings();
  const { mutate } = useSWRConfig();
  const [step, setStep] = useState<keyof typeof SAYS | null>(null);
  const over = step === "done" || step === "later";

  const close = useCallback(() => {
    setStep(null);
    // With nothing left to delete the button goes too, but only after it was
    // read what happened.
    void mutate("assistant-info");
  }, [mutate]);

  const forget = () => {
    setStep("works");
    api
      .assistantForget()
      .then((there) => setStep(there ? "done" : "later"))
      .catch(() => setStep("failed"));
  };

  return (
    <>
      <button
        type="button"
        className="assistant-quiet mx-auto block text-negative"
        onClick={() => setStep("asks")}
      >
        {t("assistant.forget")}
      </button>
      {step && (
        <Sheet
          title={t(over ? "assistant.forget" : "assistant.forget-ask")}
          keep={over ? t("assistant.close") : undefined}
          onClose={close}
          action={
            over
              ? undefined
              : { label: t("assistant.delete"), busy: step === "works", onPress: forget }
          }
        >
          {t(SAYS[step])}
        </Sheet>
      )}
    </>
  );
}

import { useState } from "react";
import { LIMITS } from "../../../shared/lib/limits";
import type { AssistantChange } from "../../../types/api/AssistantChange";
import type { AssistantNumber } from "../../../types/api/AssistantNumber";
import { docTypeLabel, documentSpec } from "../../keeper/_lib/documents";
import { SHOWN } from "../_lib/found";
import { spoken } from "../_lib/spoken";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import type { SayYes } from "./change-card";
import { Copy } from "./copy";
import { Action, Foot } from "./foot";

/** Stands for a number until it is asked to be seen: as long for a PIN as for
 * a bank account. */
const COVERED = "••••••";

/** What a number is of, and whose, on one line. */
export function useNumberName(): (number: AssistantNumber) => string {
  const { t } = useWords();
  return ({ document, label, person }) =>
    [label || docTypeLabel(t, document), person?.name].filter(Boolean).join(" · ");
}

/** A number to be kept, large enough to be read figure by figure, and put
 * right where it was misheard. Never read aloud. */
export function NumberCard({
  change: { number: understood, check },
  busy,
  onYes,
  onCancel,
}: {
  change: Extract<AssistantChange, { kind: "saveNumber" }>;
  busy: boolean;
  onYes: SayYes;
  onCancel: () => void;
}) {
  const { t } = useWords();
  const nameOf = useNumberName();
  const [label, setLabel] = useState(understood.label);
  const [written, setWritten] = useState(understood.number);
  useSaid(spoken.saveNumber);
  const { document } = understood;
  const number: AssistantNumber = { ...understood, label: label.trim(), number: written.trim() };
  // The other kinds are named by what they are.
  const named = document === "custom";
  const looked = !check || written !== understood.number;

  const confirm = () =>
    onYes(
      {
        kind: "saveNumber",
        number,
        remind_days: [...documentSpec({ documentType: document, details: {} }).defaultRemindDays],
      },
      {
        title: t("assistant.saved-number"),
        said: spoken.saved,
        about: nameOf(number),
        undone: t("assistant.unsaved-number"),
      },
    );

  return (
    <section>
      <h1 className="assistant__about" aria-live="polite">
        {t("assistant.save-number")}
      </h1>
      {named ? (
        <input
          type="text"
          value={label}
          maxLength={LIMITS.NAME}
          onChange={(event) => setLabel(event.target.value)}
          aria-label={t("keeper.custom.name")}
          className="assistant__what"
        />
      ) : (
        <p className="assistant__title">{nameOf(understood)}</p>
      )}
      <input
        type="text"
        value={written}
        maxLength={LIMITS.SHORT}
        spellCheck={false}
        autoComplete="off"
        onChange={(event) => setWritten(event.target.value)}
        aria-label={t("keeper.custom.number")}
        className={`assistant__what assistant__figures${looked ? "" : " is-unsure"}`}
      />
      <p className="assistant__note">
        {looked ? (
          t("assistant.check-number")
        ) : (
          <>
            <span className="assistant__check">{t("assistant.check")}</span>{" "}
            {t("assistant.compare-number")}
          </>
        )}
      </p>
      <Foot>
        <Action
          label={t("assistant.dont-save")}
          shortcut="escape"
          disabled={busy}
          onPress={onCancel}
        />
        <Action
          label={t("assistant.save")}
          shortcut="save"
          tone="gold"
          disabled={!number.number || (named && !number.label) || busy}
          onPress={confirm}
        />
      </Foot>
    </section>
  );
}

/** Numbers that were saved, each covered until it is pressed: others may be
 * looking at the screen. */
export function NumbersAnswer({ found }: { found: AssistantNumber[] }) {
  const nameOf = useNumberName();
  // What it is isn't told to the assistant either.
  useSaid(spoken.numbers(found.length), SHOWN);
  return (
    <section aria-live="polite" className="assistant__several">
      {found.map((number, index) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: two can be the same, and none ever moves
        <div key={index}>
          <p className="assistant__about">{nameOf(number)}</p>
          <Covered number={number.number} name={nameOf(number)} alone={found.length === 1} />
        </div>
      ))}
    </section>
  );
}

function Covered({ number, name, alone }: { number: string; name: string; alone: boolean }) {
  const { t } = useWords();
  const [shown, setShown] = useState(false);
  return (
    <div className="assistant__copied">
      <p className={`assistant__answer${shown ? "" : " is-covered"}`}>
        {shown ? number : <span aria-hidden="true">{COVERED}</span>}
      </p>
      {shown ? (
        <Copy text={number} alone={alone} />
      ) : (
        <button
          type="button"
          className="assistant__act"
          onClick={() => setShown(true)}
          aria-label={t("assistant.show-number-of").replace("{name}", name)}
        >
          {t("assistant.show-number")}
        </button>
      )}
    </div>
  );
}

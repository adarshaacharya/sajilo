import { useState } from "react";
import { LIMITS } from "../../../shared/lib/limits";
import type { AssistantChange } from "../../../types/api/AssistantChange";
import { spoken } from "../_lib/spoken";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import type { SayYes } from "./change-card";
import { Action, Foot } from "./foot";
import { WHAT } from "./styles";

/** Words for a note, to be put right before they are kept, and which note
 * they go into. Never read aloud: it can be a password. */
export function NoteCard({
  change: { text: understood, to, missing },
  busy,
  onYes,
  onCancel,
}: {
  change: Extract<AssistantChange, { kind: "addNote" }>;
  busy: boolean;
  onYes: SayYes;
  onCancel: () => void;
}) {
  const { t } = useWords();
  const [text, setText] = useState(understood);
  useSaid(spoken.addNote);
  const words = text.trim();
  const where = to?.title ?? t("assistant.todays-note");

  const confirm = () =>
    onYes(
      { kind: "addNote", text: words, to: to?.id ?? null },
      {
        title: t("assistant.noted").replace("{note}", where),
        said: spoken.noted,
        about: words,
        undone: t("assistant.unnoted"),
      },
    );

  return (
    <section>
      <h1 className="text-text-secondary" aria-live="polite">
        {t("assistant.add-note").replace("{note}", where)}
      </h1>
      <textarea
        value={text}
        rows={Math.min(5, Math.max(1, Math.ceil(text.length / 48), text.split("\n").length))}
        maxLength={LIMITS.NOTE}
        onChange={(event) => setText(event.target.value)}
        aria-label={t("assistant.note-words")}
        className={`w-[calc(100%+16px)] resize-none bg-text/6 py-px text-[17px] leading-[26px] font-medium ${WHAT}`}
      />
      {missing && (
        <p className="text-text-muted">{t("assistant.no-note").replace("{title}", missing)}</p>
      )}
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
          disabled={!words || busy}
          onPress={confirm}
        />
      </Foot>
    </section>
  );
}

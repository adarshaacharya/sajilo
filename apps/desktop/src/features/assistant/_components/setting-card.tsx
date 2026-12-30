import type { AssistantChange } from "../../../types/api/AssistantChange";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import { settingText } from "../_lib/setting-text";
import { spoken } from "../_lib/spoken";
import { useSaid } from "../_lib/use-voice";
import { useWords } from "../_lib/use-words";
import { AnswerCard } from "./answers";
import type { SayYes } from "./change-card";
import { Action, Foot } from "./foot";
import { TITLE } from "./styles";

/** A change to Sajilo itself: how it is, how it will be, and what else comes
 * of it. */
export function SettingCard({
  change: { setting, check },
  busy,
  onYes,
  onCancel,
}: {
  change: Extract<AssistantChange, { kind: "changeSetting" }>;
  busy: boolean;
  onYes: SayYes;
  onCancel: () => void;
}) {
  const words = useWords();
  const { t } = words;
  const { about, from, title, note, done } = settingText(setting, words);
  useSaid(spoken.changeSetting(setting));

  return (
    <section aria-live="polite">
      <h1 className="text-text-secondary">{about}</h1>
      <p className={TITLE}>
        {from && (
          <>
            <span className="font-medium text-text-muted">{from}</span>
            <span aria-hidden="true" className="font-medium text-text-muted">
              {" → "}
            </span>
          </>
        )}
        {title}
      </p>
      {check && (
        <p className="text-text-muted">
          <span className="font-semibold text-accent-mark">{t("assistant.check")}</span>{" "}
          {t("assistant.compare-times")}
        </p>
      )}
      {note && <p className="text-text-muted">{note}</p>}
      <Foot>
        <Action
          label={t("assistant.leave-it")}
          shortcut="escape"
          disabled={busy}
          onPress={onCancel}
        />
        <Action
          label={t("assistant.change")}
          shortcut="save"
          tone="gold"
          disabled={busy}
          onPress={() =>
            onYes(
              { kind: "changeSetting", setting },
              {
                title: t("assistant.changed"),
                said: spoken.changed,
                about: done,
                undone: t("assistant.changed-back"),
              },
            )
          }
        />
      </Foot>
    </section>
  );
}

/** Sajilo is as it was asked to be. */
export function AlreadyAnswer({
  look: { setting },
}: {
  look: Extract<AssistantLook, { kind: "already" }>;
}) {
  const words = useWords();
  const { about, title } = settingText(setting, words);
  useSaid(spoken.already, { already: true });
  return <AnswerCard about={about} answer={title} note={words.t("assistant.already")} />;
}

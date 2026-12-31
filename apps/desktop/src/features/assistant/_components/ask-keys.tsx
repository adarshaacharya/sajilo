import { useSettings } from "../../../shared/context/settings-context";
import { SHORTCUT_OFF, type ShortcutRecorder, shortKeyLabel } from "../../../shared/lib/shortcut";
import { Action, Foot, KeyCap } from "./foot";
import { ACT, TONES } from "./styles";

/** Two of the shell's reasons are about the keys being someone else's; the
 * rest come down to pressing two more keys with it. */
const TAKEN = ["taken", "in-use"];

export function works({ shortcut }: ShortcutRecorder): boolean {
  return Boolean(
    shortcut && !shortcut.wayland && shortcut.working && shortcut.current !== SHORTCUT_OFF,
  );
}

/** Why the keys that were pressed can't be used. */
export function whyNot(problem: string, t: ReturnType<typeof useSettings>["t"]): string {
  return t(TAKEN.includes(problem) ? "assistant.keys-taken" : "assistant.keys-two").replace(
    "{alt}",
    shortKeyLabel("Alt"),
  );
}

/** The keys as they are printed, where some work. */
export function keysOf(recorder: ShortcutRecorder): string | null {
  if (!recorder.shortcut || !works(recorder)) return null;
  return recorder.shortcut.current.split("+").map(shortKeyLabel).join(" ");
}

/** The keys open this window, and haven't been used enough to be known. */
export function areToLearn(recorder: ShortcutRecorder): boolean {
  return works(recorder) && !recorder.shortcut?.known;
}

/**
 * The keys that open this window, learnt by seeing them there: gone once they
 * have been used a few times. Pressed, it records others. Where none work, it
 * offers to set them. The first answer also says in words what they do.
 */
export function AskKeys({ recorder, inWords }: { recorder: ShortcutRecorder; inWords: boolean }) {
  const { t } = useSettings();
  const { shortcut, start } = recorder;
  if (!shortcut || shortcut.wayland) return null;
  const working = works(recorder);
  if (working && !areToLearn(recorder)) return null;
  const change = t(working ? "assistant.change-shortcut" : "assistant.set-shortcut");
  return (
    <>
      {working && inWords && <p className="truncate pl-2">{t("assistant.from-any-app")}</p>}
      <button
        type="button"
        className={`${ACT} ${TONES.quiet}`}
        onClick={start}
        aria-label={change}
        title={change}
      >
        {working ? <Pressed keys={shortcut.current.split("+")} /> : change}
      </button>
    </>
  );
}

function Pressed({ keys }: { keys: string[] }) {
  return <KeyCap>{keys.map(shortKeyLabel).join(" ")}</KeyCap>;
}

/** The last row while new keys are pressed, or when they couldn't be used. */
export function NewKeys({ recorder }: { recorder: ShortcutRecorder }) {
  const { t } = useSettings();
  const { recording, held, problem, start, stop } = recorder;
  return (
    <>
      <p className="truncate pl-2" role="status">
        {!recording ? (
          whyNot(problem ?? "", t)
        ) : held.length > 0 ? (
          <Pressed keys={held} />
        ) : (
          t("assistant.press-keys")
        )}
      </p>
      <Foot>
        {recording ? (
          <Action label={t("assistant.cancel")} shortcut="escape" onPress={stop} />
        ) : (
          <Action label={t("assistant.try-again")} tone="main" onPress={start} />
        )}
      </Foot>
    </>
  );
}

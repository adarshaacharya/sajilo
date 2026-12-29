import { useState } from "react";
import { Icon } from "../../../shared/components/icon";
import { useSettings } from "../../../shared/context/settings-context";
import { LIMITS } from "../../../shared/lib/limits";

/**
 * The top of the Links page: a box to paste a link into, and "Save copied
 * link" for the one already on the clipboard. With something in the box the
 * button saves that instead. What counts as a link is the shell's to say: a
 * refusal shows under the box, and what was typed stays to be put right.
 */
export function SaveBar({
  busy,
  onSave,
  onSaveCopied,
}: {
  busy: boolean;
  /** Saves what was pasted; rejects with words to show when it can't. */
  onSave: (address: string) => Promise<void>;
  onSaveCopied: () => void;
}) {
  const { t } = useSettings();
  const [address, setAddress] = useState("");
  const [error, setError] = useState<string | null>(null);
  const typed = address.trim() !== "";

  const change = (value: string) => {
    setAddress(value);
    setError(null);
  };

  const save = async () => {
    if (busy || !typed) return;
    try {
      await onSave(address);
      change("");
    } catch (failure) {
      setError(String(failure));
    }
  };

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <div className={`notes-jot field-shell${typed ? " is-active" : ""}`}>
        <Icon name="link" className="size-3 shrink-0 text-text-muted" />
        <input
          // Not `type="url"`: the webview's own check would refuse the form
          // before the shell is asked.
          type="text"
          inputMode="url"
          autoComplete="off"
          autoCapitalize="off"
          spellCheck={false}
          value={address}
          // Room for more than fits, so a link too long to save is refused
          // whole rather than cut to one that isn't.
          maxLength={LIMITS.LINK * 4}
          onChange={(event) => change(event.target.value)}
          onKeyDown={(event) => {
            if (event.key !== "Escape" || !address) return;
            event.preventDefault();
            event.stopPropagation();
            change("");
          }}
          placeholder={t("links.card.paste")}
          aria-label={t("links.card.paste")}
          aria-invalid={error !== null}
          aria-describedby={error ? "links-save-error" : undefined}
          className="min-w-0 flex-1 bg-transparent text-[13px] outline-none placeholder:text-text-muted"
        />
        {typed ? (
          <button type="submit" disabled={busy} className="notes-jot__add">
            {t("links.save")}
          </button>
        ) : (
          <button
            type="button"
            onClick={onSaveCopied}
            disabled={busy}
            className="notes-jot__add is-quiet"
          >
            {t("links.save-copied")}
          </button>
        )}
      </div>
      {error && (
        <p id="links-save-error" role="alert" className="links-edit__error px-2 pt-1">
          {error}
        </p>
      )}
    </form>
  );
}

import { Keys, ShortcutField } from "../../../shared/components/shortcut-field";
import { useSettings } from "../../../shared/context/settings-context";
import { SHORTCUT_OFF, useShortcut } from "../../../shared/lib/shortcut";

/**
 * At the end of Notes' jot box: the keys that jot from any other app, or an
 * invitation to pick some. Opens [`QuickNoteShortcut`] to change them.
 */
export function QuickNoteShortcutChip({ open, onToggle }: { open: boolean; onToggle: () => void }) {
  const { t } = useSettings();
  const { data: shortcut } = useShortcut("quickNote");
  if (!shortcut) return null;
  return (
    <button
      type="button"
      onClick={onToggle}
      aria-expanded={open}
      aria-label={t("settings.quick-note-shortcut")}
      title={t("settings.quick-note-hint")}
      className="notes-shortcut"
    >
      {shortcut.current === SHORTCUT_OFF ? (
        t("notes.set-shortcut")
      ) : (
        <Keys keys={shortcut.current.split("+")} />
      )}
    </button>
  );
}

/** The keys that open the quick note from any app, to record or turn off. */
export function QuickNoteShortcut() {
  const { t } = useSettings();
  return (
    <div className="surface-card p-2.5">
      <ShortcutField
        target="quickNote"
        hint={t("settings.quick-note-hint")}
        wayland={t("settings.quick-note-wayland")}
      />
    </div>
  );
}

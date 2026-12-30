import { useEffect } from "react";

export const SETTINGS_CHANGED = "sajilo://settings-changed";

/** Each setting that changed, by its key; null where it is unset again. */
type Changed = Record<string, unknown>;

/** Runs `onChanged` when the shell changes settings by itself, because the
 * assistant was asked to. What a page changes, it shows already. */
export function useSettingsChanged(onChanged: (changed: Changed) => void): void {
  useEffect(() => {
    let stop: (() => void) | undefined;
    let live = true;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen<Changed>(SETTINGS_CHANGED, ({ payload }) => onChanged(payload ?? {})),
      )
      .then((unlisten) => {
        if (live) stop = unlisten;
        else unlisten();
      })
      .catch(() => {});
    return () => {
      live = false;
      stop?.();
    };
  }, [onChanged]);
}

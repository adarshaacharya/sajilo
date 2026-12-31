import { useEffect } from "react";

const PLANS_CHANGED = "sajilo://plans-changed";

/** Tells the other windows a plan was saved or removed here. */
export async function announcePlansChanged(): Promise<void> {
  const { emit } = await import("@tauri-apps/api/event");
  await emit(PLANS_CHANGED).catch(() => {});
}

/** Runs `onChanged` when another window saves or removes a plan. */
export function usePlansChanged(onChanged: () => void): void {
  useEffect(() => {
    let stop: (() => void) | undefined;
    let live = true;
    import("@tauri-apps/api/event")
      .then(({ listen }) => listen(PLANS_CHANGED, onChanged))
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

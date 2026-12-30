import { useCallback, useEffect, useState } from "react";
import { api } from "./ipc";
import { useSettingsChanged } from "./settings-changed";

/** Lists saved by `savePersistedList`, each under its key. */
const saved = new EventTarget();

/** Saves a list from outside the screen that shows it, which picks it up at
 * once if it is open. */
export async function savePersistedList(key: string, items: string[]): Promise<void> {
  await api.setSetting(key, items);
  saved.dispatchEvent(new CustomEvent(key, { detail: items }));
}

/**
 * The third value turns true once the stored list has been read (or failed
 * to be). Screens that hide something *because* it is in the list wait for it,
 * so the item does not flash in and back out.
 */
export function usePersistedList(
  key: string,
): [string[], (next: string[] | ((current: string[]) => string[])) => void, boolean] {
  const [items, setItems] = useState<string[]>([]);
  const [loaded, setLoaded] = useState(false);

  useEffect(() => {
    let cancelled = false;
    api
      .getSetting<string[]>(key)
      .then((stored) => {
        if (!cancelled && Array.isArray(stored)) setItems(stored);
      })
      .catch(() => {})
      .finally(() => {
        if (!cancelled) setLoaded(true);
      });
    return () => {
      cancelled = true;
    };
  }, [key]);

  useEffect(() => {
    const accept = (event: Event) => setItems((event as CustomEvent<string[]>).detail);
    saved.addEventListener(key, accept);
    return () => saved.removeEventListener(key, accept);
  }, [key]);

  useSettingsChanged(
    useCallback(
      (changed) => {
        if (!(key in changed)) return;
        const next = changed[key];
        setItems(Array.isArray(next) ? next : []);
      },
      [key],
    ),
  );

  const update = (next: string[] | ((current: string[]) => string[])) => {
    setItems((current) => {
      const resolved =
        typeof next === "function" ? (next as (c: string[]) => string[])(current) : next;
      api.setSetting(key, resolved).catch(() => {});
      return resolved;
    });
  };

  return [items, update, loaded];
}

export function usePersistedString(key: string): [string | null, (next: string | null) => void] {
  const [value, setValue] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    api
      .getSetting<string>(key)
      .then((stored) => {
        if (!cancelled && stored) setValue(stored);
      })
      .catch(() => {});
    return () => {
      cancelled = true;
    };
  }, [key]);

  useSettingsChanged(
    useCallback(
      (changed) => {
        if (!(key in changed)) return;
        const next = changed[key];
        setValue(typeof next === "string" ? next : null);
      },
      [key],
    ),
  );

  const update = (next: string | null) => {
    setValue(next);
    (next === null ? api.deleteSetting(key) : api.setSetting(key, next)).catch(() => {});
  };

  return [value, update];
}

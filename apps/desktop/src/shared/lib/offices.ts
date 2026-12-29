import { useEffect, useSyncExternalStore } from "react";
import type { Office } from "../../types/api/Office";
import type { OfficesPack } from "../../types/api/OfficesPack";
import type { Language } from "./i18n";
import { api } from "./ipc";

/* Every government office, from the signed `offices` config pack. Unlike the
 * small `directory` pack it isn't compiled into the web bundle as well: at
 * 800 KB it is read from the shell the first time a screen asks for it. */

export type OfficesState =
  | { status: "loading" }
  | { status: "ready"; pack: OfficesPack }
  | { status: "failed" };

let state: OfficesState = { status: "loading" };
let requested = false;
const listeners = new Set<() => void>();

function set(next: OfficesState) {
  state = next;
  for (const listener of listeners) listener();
}

function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => listeners.delete(listener);
}

export async function loadOffices() {
  requested = true;
  try {
    const { directory } = await api.configOffices();
    set({ status: "ready", pack: directory });
  } catch {
    // A list already on screen stays; only a first read can fail visibly.
    if (state.status !== "ready") set({ status: "failed" });
  }
}

/** New config was installed: read it again, if any screen has read it yet. */
export function refreshOffices() {
  if (requested) void loadOffices();
}

export function useOffices(): OfficesState {
  useEffect(() => {
    if (!requested) void loadOffices();
  }, []);
  return useSyncExternalStore(
    subscribe,
    () => state,
    () => state,
  );
}

export function officeName(office: Office, language: Language): string {
  return language === "ne" ? office.nameNe : office.name;
}

/** `tokhamun.gov.np` */
export function siteOf(url: string): string {
  try {
    return new URL(url).hostname.replace(/^www\./, "");
  } catch {
    return url;
  }
}

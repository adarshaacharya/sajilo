import { useEffect, useSyncExternalStore } from "react";
import type { Office } from "../../types/api/Office";
import type { OfficesPack } from "../../types/api/OfficesPack";
import type { Place } from "../../types/api/Place";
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

/* ------------------------------------------------------------------ search */

/**
 * Spelling folded to what people agree on. A Nepali name has many roman
 * spellings (Bheemdatta, Bhimdatta) and is often typed with the wrong vowel
 * length or व for ब, so those differences don't count.
 */
function fold(text: string): string {
  return (
    text
      .toLowerCase()
      .replace(/aa/g, "a")
      .replace(/ee/g, "i")
      .replace(/oo/g, "u")
      .replace(/chh/g, "ch")
      .replace(/sh/g, "s")
      .replace(/ph/g, "f")
      .replace(/[wv]/g, "b")
      .replace(/ी/g, "ि")
      .replace(/ू/g, "ु")
      .replace(/ई/g, "इ")
      .replace(/ऊ/g, "उ")
      .replace(/व/g, "ब")
      .replace(/[शष]/g, "स")
      // Nasals are written several ways: ँ, ं, or ङ् ञ् ण् न् म्.
      .replace(/[ँं]|[ङञणनम]्/g, "")
      .replace(/[\u200b-\u200f]/g, "")
      .replace(/[^\p{L}\p{M}\p{N}]+/gu, " ")
      .trim()
  );
}

type Indexed = { office: Office; names: string[]; all: string };

const indexes = new WeakMap<Office[], Indexed[]>();

function indexOf(offices: Office[], places: Place[]): Indexed[] {
  const cached = indexes.get(offices);
  // The place names arrive on their own; until then, index without keeping it.
  if (cached) return cached;
  const inNepali = new Map(places.map((place) => [place.district, place.districtNe]));
  const provinces = new Map(places.map((place) => [place.province, place.provinceNe]));
  const index = offices.map((office) => {
    const names = [fold(office.name), fold(office.nameNe)];
    const rest = [
      office.district,
      office.district && inNepali.get(office.district),
      office.province,
      office.province && provinces.get(office.province),
      office.website && siteOf(office.website),
      office.keywords,
    ];
    return { office, names, all: [...names, fold(rest.filter(Boolean).join(" "))].join(" ") };
  });
  if (places.length > 0) indexes.set(offices, index);
  return index;
}

/**
 * Offices matching every word of the query, in either script, by name,
 * district, province or web address. Names that start with the query come
 * first, then names with a word that does; the rest keep the list's order.
 */
export function searchOffices(offices: Office[], places: Place[], query: string): Office[] {
  const needle = fold(query);
  if (!needle) return [];
  const words = needle.split(" ");
  const rank = (entry: Indexed) => {
    if (!words.every((word) => entry.all.includes(word))) return null;
    if (entry.names.some((name) => name.startsWith(needle))) return 0;
    if (entry.names.some((name) => name.includes(` ${needle}`))) return 1;
    if (entry.names.some((name) => name.includes(needle))) return 2;
    return 3;
  };
  return indexOf(offices, places)
    .map((entry) => ({ office: entry.office, rank: rank(entry) }))
    .filter((entry): entry is { office: Office; rank: number } => entry.rank !== null)
    .sort((a, b) => a.rank - b.rank)
    .map((entry) => entry.office);
}

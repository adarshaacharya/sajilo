import { useEffect, useState } from "react";
import type { AssistantVolume } from "../../types/api/AssistantVolume";
import * as player from "./audio";
import { api } from "./ipc";
import { loadedValue } from "./load-state";
import { track } from "./usage";

/**
 * The radio from another window. It plays in the popover, which is hidden and
 * never closed, so that it goes on whatever else is opened and shut: another
 * window only says what to do, and is told how it goes.
 */
type Order =
  | { kind: "play"; slug: string; name: string }
  | { kind: "stop" }
  | { kind: "volume"; volume: AssistantVolume }
  | { kind: "quiet"; on: boolean }
  | { kind: "tell" };

const ORDER = "sajilo://radio-order";
const NOW = "sajilo://radio-now";
/** What "louder" is, of 1. */
const STEP = 0.2;

const events = () => import("@tauri-apps/api/event");

function send(order: Order) {
  void events()
    .then(({ emitTo }) => emitTo("main", ORDER, order))
    .catch(() => {});
}

export const radio = {
  play: (slug: string, name: string) => send({ kind: "play", slug, name }),
  stop: () => send({ kind: "stop" }),
  volume: (volume: AssistantVolume) => send({ kind: "volume", volume }),
  quiet: (on: boolean) => send({ kind: "quiet", on }),
};

/** How the radio is now, in a window that isn't the popover; null until that
 * is known. */
export function useRadio(): player.PlayerState | null {
  const [state, setState] = useState<player.PlayerState | null>(null);
  useEffect(
    () =>
      listening<player.PlayerState>(NOW, setState, () => {
        send({ kind: "tell" });
      }),
    [],
  );
  return state;
}

/** Does what other windows ask of the radio; for the popover alone. */
export function useRadioOrders() {
  useEffect(() => {
    const tell = () => {
      const now = player.getState();
      void events()
        .then(({ emit }) => emit(NOW, now))
        .catch(() => {});
    };
    const stop = listening<Order>(ORDER, (order) => {
      switch (order.kind) {
        case "play":
          return playStation(order.slug, order.name);
        case "stop":
          return player.stop();
        case "volume":
          return player.setVolume(volumeAfter(order.volume, player.getState().volume));
        case "quiet":
          return player.keepQuiet(order.on);
        case "tell":
          return tell();
      }
    });
    const quit = player.subscribe(tell);
    return () => {
      stop();
      quit();
    };
  }, []);
}

function playStation(slug: string, name: string) {
  const now = player.getState();
  if (now.nowPlaying?.slug === slug && (now.isPlaying || now.isLoading)) return;
  track("action.radio-play");
  void player.tune({ slug, name }, async () => {
    const stations = loadedValue(await api.getStations(false))?.stations;
    const { frequency, logoUrl, streamUrl } =
      stations?.find((station) => station.slug === slug) ?? {};
    return {
      station: { slug, name, frequency, logoUrl },
      streamUrl: streamUrl ?? (await api.stationStream(slug)),
    };
  });
}

/** Louder than nothing is what it was before it was muted. */
function volumeAfter(change: AssistantVolume, now: number): number {
  const before = player.volumeBeforeMute();
  switch (change.kind) {
    case "up":
      return now === 0 ? before : now + STEP;
    case "down":
      return now - STEP;
    case "mute":
      return 0;
    case "unmute":
      return now === 0 ? before : now;
    case "to":
      return change.percent / 100;
  }
}

/** Listens until the answer is called. `ready` once it does. */
function listening<T>(name: string, heard: (payload: T) => void, ready?: () => void): () => void {
  let live = true;
  let stop: (() => void) | undefined;
  events()
    .then(({ listen }) => listen<T>(name, ({ payload }) => heard(payload)))
    .then((unlisten) => {
      if (!live) return unlisten();
      stop = unlisten;
      ready?.();
    })
    .catch(() => {});
  return () => {
    live = false;
    stop?.();
  };
}

import { useCallback, useEffect } from "react";
import { useSWRConfig } from "swr";
import { useSettings } from "../context/settings-context";
import { refreshDirectory } from "../lib/directory";
import { api } from "../lib/ipc";
import { catchAsFailed } from "../lib/load-state";
import { refreshOffices } from "../lib/offices";

/** Mirrors native background refreshes into SWR so an open screen updates
 * immediately and unopened screens are warm when the user visits them. */
export function BackgroundFeedRefresh() {
  const { modules } = useSettings();
  const { mutate } = useSWRConfig();

  const syncCaches = useCallback(async () => {
    const refreshes: Promise<unknown>[] = [];

    refreshes.push(
      mutate("announcement", catchAsFailed(api.getAnnouncement(false)), {
        revalidate: false,
      }),
    );

    if (modules.newsEnabled) {
      refreshes.push(
        mutate("news", catchAsFailed(api.getNews(false)), {
          revalidate: false,
        }),
      );
    }
    if (modules.weatherEnabled) {
      refreshes.push(
        mutate(
          // The home place: the one the home screen and tray show.
          `weather:${modules.weatherLocation}`,
          catchAsFailed(api.getWeather(false, modules.weatherLocation)),
          { revalidate: false },
        ),
      );
    }
    if (modules.forexEnabled) {
      refreshes.push(
        mutate("forex", catchAsFailed(api.getForex(false)), {
          revalidate: false,
        }),
      );
    }
    if (modules.bazarEnabled) {
      refreshes.push(
        mutate("bazar-feeds", api.getBazar(false), { revalidate: false }),
        mutate("bazar-stocks", catchAsFailed(api.getStocks(false)), {
          revalidate: false,
        }),
      );
    }
    if (modules.rashifalEnabled) {
      refreshes.push(
        mutate("rashifal", catchAsFailed(api.getRashifal(false)), {
          revalidate: false,
        }),
      );
    }
    if (modules.radioEnabled) {
      refreshes.push(
        mutate("radio-stations", catchAsFailed(api.getStations(false)), {
          revalidate: false,
        }),
      );
    }

    await Promise.allSettled(refreshes);
  }, [modules, mutate]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen("sajilo://feeds-refreshed", () => {
          void syncCaches();
        }),
      )
      .then((stop) => {
        unlisten = stop;
      })
      .catch(() => {});

    return () => unlisten?.();
  }, [syncCaches]);

  // New config installed: notices and the directory read from it, so show
  // them now rather than at the next screen visit.
  useEffect(() => {
    let unlisten: (() => void) | undefined;
    import("@tauri-apps/api/event")
      .then(({ listen }) =>
        listen("sajilo://config-changed", () => {
          void refreshDirectory();
          refreshOffices();
          void mutate("announcement", catchAsFailed(api.getAnnouncement(false)), {
            revalidate: false,
          });
        }),
      )
      .then((stop) => {
        unlisten = stop;
      })
      .catch(() => {});

    return () => unlisten?.();
  }, [mutate]);

  return null;
}

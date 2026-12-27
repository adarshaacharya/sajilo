import useSWR from "swr";
import { api } from "./ipc";

/**
 * Whether a link copied in any app brings up a card offering to save it, and
 * the switch for it, shown on the Links page and in Settings alike. Null where
 * this system can't (Linux), and until it is known: no switch is shown then.
 */
export function useLinkOffer(): [boolean | null, (enabled: boolean) => void] {
  const { data, mutate } = useSWR("link-offer", () => api.linkOfferEnabled());
  const set = (enabled: boolean) => {
    void mutate(
      api.setLinkOfferEnabled(enabled).then(() => enabled),
      { optimisticData: enabled, rollbackOnError: true, revalidate: false },
    ).catch(() => {});
  };
  return [data ?? null, set];
}

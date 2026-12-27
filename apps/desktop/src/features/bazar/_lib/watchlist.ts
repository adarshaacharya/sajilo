import { api } from "../../../shared/lib/ipc";
import { loadedValue } from "../../../shared/lib/load-state";
import { savePersistedList } from "../../../shared/lib/persisted";
import { quoteOf } from "./stock-tone";

export const WATCHLIST_KEY = "stockWatchlist";
export const WATCHLIST_LIMIT = 12;

/** `unknown` is a symbol NEPSE doesn't list; `unavailable` is no list of
 * companies to check it against, so nothing was followed. */
export type FollowResult = "followed" | "already" | "full" | "unknown" | "unavailable";

/** Follows a company without the Shares screen open, by its symbol. */
export async function followShare(symbol: string): Promise<FollowResult> {
  const snapshot = loadedValue(await api.getStocks(false));
  if (!snapshot) return "unavailable";
  const company = quoteOf(snapshot, symbol.trim());
  if (!company) return "unknown";
  const wanted = company.symbol.toUpperCase();
  const stored = await api.getSetting<string[]>(WATCHLIST_KEY);
  const watchlist = Array.isArray(stored) ? stored : [];
  if (watchlist.some((item) => item.toUpperCase() === wanted)) return "already";
  if (watchlist.length >= WATCHLIST_LIMIT) return "full";
  await savePersistedList(WATCHLIST_KEY, [...watchlist, wanted]);
  return "followed";
}

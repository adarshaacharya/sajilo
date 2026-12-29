import { hasWords, sameName } from "../../../shared/lib/directory-search";
import type { StockQuote } from "../../../types/api/StockQuote";

/** By its symbol, else by its name, each as written or as said: `नबिल` is
 * NABIL. Only when one company goes by it: never a guess between two. */
export function findShare(quotes: StockQuote[], company: string): StockQuote | undefined {
  const asked = company.trim().toUpperCase();
  if (!asked) return undefined;
  const ways: ((quote: StockQuote) => boolean)[] = [
    (quote) => quote.symbol.toUpperCase() === asked,
    (quote) => sameName(quote.symbol, company),
    (quote) => quote.companyName?.toUpperCase().includes(asked) ?? false,
    (quote) => hasWords(quote.companyName ?? "", company),
  ];
  for (const goesBy of ways) {
    const found = quotes.filter(goesBy);
    if (found.length > 0) return found.length === 1 ? found[0] : undefined;
  }
  return undefined;
}

import type { NewsItem } from "../../../types/api/NewsItem";

const DEVANAGARI = /[\u0900-\u097f]/;
export const inNepali = (item: NewsItem) => DEVANAGARI.test(item.title);

/**
 * The first few of many, newest first as they came: a story each from as many
 * newsrooms as there are, or one busy paper would fill the list, and those
 * that can be read out before the ones in English.
 */
export function topStories(items: NewsItem[], many: number): NewsItem[] {
  const seen = new Set<string>();
  const firsts: NewsItem[] = [];
  const rest: NewsItem[] = [];
  for (const item of items) {
    const newsroom = item.sourceKey ?? item.source;
    (seen.has(newsroom) ? rest : firsts).push(item);
    seen.add(newsroom);
  }
  return [
    ...firsts.filter(inNepali),
    ...rest.filter(inNepali),
    ...firsts.filter((item) => !inNepali(item)),
    ...rest.filter((item) => !inNepali(item)),
  ].slice(0, many);
}

import { digits, type NumeralStyle } from "../../../shared/lib/numerals";

/** "620 MB", or from a thousand up "1.2 GB". What has to be freed is rounded
 * up, so that freeing it is enough. */
export function sizeText(mb: number, numerals: NumeralStyle, round = Math.round): string {
  if (mb < 1000) return `${digits(mb, numerals)} MB`;
  const tenths = round(mb / 100);
  return `${digits(Math.floor(tenths / 10), numerals)}.${digits(tenths % 10, numerals)} GB`;
}

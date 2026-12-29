import { digits, type NumeralStyle } from "../../../shared/lib/numerals";

/** "620 MB", or from a thousand up "1.2 GB". */
export function sizeText(mb: number, numerals: NumeralStyle): string {
  if (mb < 1000) return `${digits(mb, numerals)} MB`;
  const tenths = Math.ceil(mb / 100);
  return `${digits(Math.floor(tenths / 10), numerals)}.${digits(tenths % 10, numerals)} GB`;
}

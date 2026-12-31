import type { LandUnit } from "../../../types/api/LandUnit";
import type { WeightUnit } from "../../../types/api/WeightUnit";

/** What a unit is called, in English and in Nepali. */
export const UNITS: Record<LandUnit | WeightUnit, { en: string; ne: string }> = {
  ropani: { en: "ropani", ne: "रोपनी" },
  aana: { en: "aana", ne: "आना" },
  paisa: { en: "paisa", ne: "पैसा" },
  daam: { en: "daam", ne: "दाम" },
  bigha: { en: "bigha", ne: "बिघा" },
  kattha: { en: "kattha", ne: "कठ्ठा" },
  dhur: { en: "dhur", ne: "धुर" },
  squareFeet: { en: "sq ft", ne: "वर्ग फिट" },
  squareMetre: { en: "m²", ne: "वर्ग मिटर" },
  tola: { en: "tola", ne: "तोला" },
  gram: { en: "gram", ne: "ग्राम" },
  tenGram: { en: "× 10 gram", ne: "दश ग्राम" },
  ounce: { en: "troy ounce", ne: "ट्रोय औंस" },
};

import type { IconName } from "../../../shared/components/icon";
import type { Office } from "../../../types/api/Office";
import type { OfficeKind } from "../../../types/api/OfficeKind";

/** The lists the Offices section is browsed by. Every kind is in one of them. */
export const OFFICE_LISTS = {
  district: {
    icon: "place",
    kinds: [
      "districtAdministration",
      "metropolitanCity",
      "subMetropolitanCity",
      "municipality",
      "ruralMunicipality",
      "districtCoordination",
      "areaAdministration",
      "borderAdministration",
    ],
  },
  provinces: {
    icon: "land",
    kinds: [
      "chiefMinister",
      "provinceHead",
      "provincialAssembly",
      "provincialServiceCommission",
      "provincialMinistry",
    ],
  },
  ministries: { icon: "government", kinds: ["ministry"] },
  state: { icon: "flag", kinds: ["headOfState", "primeMinister", "parliament", "judiciary"] },
  departments: { icon: "office", kinds: ["service", "department"] },
  commissions: { icon: "shield", kinds: ["constitutionalBody", "commission"] },
  authorities: { icon: "banknote", kinds: ["regulator", "authority", "fund", "company"] },
  // Not a globe: in the Directory that is a website.
  missions: { icon: "airplane", kinds: ["mission"] },
} as const satisfies Record<string, { icon: IconName; kinds: readonly OfficeKind[] }>;

export type OfficeList = keyof typeof OFFICE_LISTS;

/** What stands for an office in a row, by what kind of place it is. */
export function officeIcon(kind: OfficeKind): IconName {
  switch (kind) {
    case "metropolitanCity":
    case "subMetropolitanCity":
    case "municipality":
    case "ruralMunicipality":
      return "place";
    case "headOfState":
    case "primeMinister":
    case "chiefMinister":
    case "provinceHead":
      return "flag";
    case "ministry":
    case "provincialMinistry":
    case "parliament":
    case "provincialAssembly":
    case "judiciary":
    case "districtAdministration":
      return "government";
    case "mission":
      return "airplane";
    default:
      return "office";
  }
}

/** The list an office is found under. */
export function listOf(kind: OfficeKind): OfficeList {
  const lists = Object.keys(OFFICE_LISTS) as OfficeList[];
  const holds = (list: OfficeList) =>
    (OFFICE_LISTS[list].kinds as readonly OfficeKind[]).includes(kind);
  return lists.find(holds) ?? "departments";
}

/** The offices of a list, in the order its kinds are named. */
export function officesIn(offices: Office[], list: OfficeList): Office[] {
  const kinds: readonly OfficeKind[] = OFFICE_LISTS[list].kinds;
  return offices
    .filter((office) => kinds.includes(office.kind))
    .sort((a, b) => kinds.indexOf(a.kind) - kinds.indexOf(b.kind));
}

/** Consecutive runs under one heading, in first-seen order. */
export function groupBy<T>(items: T[], heading: (item: T) => string): [string, T[]][] {
  const groups = new Map<string, T[]>();
  for (const item of items) {
    const key = heading(item);
    groups.set(key, [...(groups.get(key) ?? []), item]);
  }
  return [...groups];
}

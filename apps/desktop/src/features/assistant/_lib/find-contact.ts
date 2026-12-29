import { searchDirectory } from "../../../shared/lib/directory-search";
import type { Contact } from "../../../types/api/Contact";
import type { DirectoryPack } from "../../../types/api/DirectoryPack";
import type { Website } from "../../../types/api/Website";

export interface FoundContact {
  /** Numbers or sites, never both, the best first. */
  contacts: Contact[];
  websites: Website[];
  /** What was asked for isn't in the directory; these are near it. */
  closest: boolean;
}

/** More than this is the directory's own page. */
const MOST = 3;

/** The numbers of what was asked for, or its sites: whichever was wanted, and
 * the other where there is only that. */
export function findContact(
  directory: DirectoryPack,
  name: string,
  website: boolean,
): FoundContact {
  const found = searchDirectory(name, { directory, offices: [], places: [], district: "" });
  const contacts = best(directory.contacts, name, [
    ...found.needs.map((need) => need.contacts),
    found.contacts,
  ]);
  const websites = best(directory.websites, name, [
    ...found.needs.map((need) => need.websites),
    found.websites,
  ]);
  const sites = website ? websites.length > 0 : contacts.length === 0;
  return {
    contacts: sites ? [] : contacts,
    websites: sites ? websites : [],
    closest: found.closest,
  };
}

/** The one by exactly that name, else the first group that has any. */
function best<T extends { name: string; nameNe: string }>(
  all: T[],
  name: string,
  groups: T[][],
): T[] {
  const asked = name.trim().toLowerCase();
  const exact = all.find((each) => each.name.toLowerCase() === asked || each.nameNe === asked);
  return exact ? [exact] : (groups.find((group) => group.length > 0) ?? []).slice(0, MOST);
}

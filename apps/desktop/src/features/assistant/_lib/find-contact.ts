import { fold, type NeedFound, searchDirectory } from "../../../shared/lib/directory-search";
import type { AssistantLook } from "../../../types/api/AssistantLook";
import type { Contact } from "../../../types/api/Contact";
import type { DirectoryNeed } from "../../../types/api/DirectoryNeed";
import type { DirectoryPack } from "../../../types/api/DirectoryPack";
import type { Website } from "../../../types/api/Website";

export interface FoundContact {
  /** What was asked for. */
  about: string;
  /** Numbers or sites, never both, the best first. */
  contacts: Contact[];
  websites: Website[];
  /** What was asked for isn't in the directory; these are near it. */
  closest: boolean;
  /** What the first of them handles, where it isn't the one that was named:
   * "hospital" finds a ministry's number, for free treatment. */
  handles: DirectoryNeed | null;
}

/** More than this is the directory's own page. */
const MOST = 3;

type Asked = Omit<Extract<AssistantLook, { kind: "contact" }>, "kind">;

/** The numbers of what was asked for, or its sites: whichever was wanted, and
 * the other where there is only that. With the word before the name where that
 * was said: "Bir hospital" isn't here, and any hospital's number isn't its. */
export function findContact(directory: DirectoryPack, asked: Asked): FoundContact {
  const alone = find(directory, asked.name, asked.website);
  if (!asked.said) return { ...alone, about: asked.name };
  const said = find(directory, asked.said, asked.website);
  if (many(said) > 0 && !said.closest) return { ...said, about: asked.said };
  // Nothing goes by all of it. The one that goes by the name is nearer than
  // what sounds like the other word: "chito" isn't the traffic police.
  const named = many(said) === 0 || (many(alone) === 1 && !alone.closest);
  return { ...(named ? alone : said), closest: true, about: asked.said };
}

const many = (found: Pick<FoundContact, "contacts" | "websites">) =>
  found.contacts.length + found.websites.length;

function find(
  directory: DirectoryPack,
  name: string,
  website: boolean,
): Omit<FoundContact, "about"> {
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
    handles: handled(name, sites ? websites[0] : contacts[0], found.needs),
  };
}

function handled(
  name: string,
  first: Contact | Website | undefined,
  needs: NeedFound[],
): DirectoryNeed | null {
  if (!first) return null;
  const own = fold(`${first.name} ${first.nameNe}`).split(" ");
  if (
    fold(name)
      .split(" ")
      .some((word) => own.includes(word))
  )
    return null;
  const of = ({ contacts, websites }: NeedFound) =>
    [...contacts, ...websites].some((each) => each === first);
  return needs.find(of)?.need ?? null;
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

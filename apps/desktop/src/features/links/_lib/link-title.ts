import type { LinkSummary } from "../../../types/api/LinkSummary";
import { bareAddress, linkLabel, type Mark } from "../../notes/_lib/link-label";

/** What a saved link is called: the user's words, else the short name of a
 * site we know (`owner/repo` on GitHub), else its whole address, so two pages
 * of one site never read the same. Empty when there is neither. */
export function linkTitle(link: LinkSummary): { text: string; mark: Mark | null } {
  const label = link.address ? linkLabel(link.address) : null;
  const short = label?.site ? label.text : link.address && bareAddress(link.address);
  return { text: link.words || short || "", mark: label?.mark ?? null };
}

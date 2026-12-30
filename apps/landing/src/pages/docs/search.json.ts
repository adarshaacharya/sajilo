// Every word in the docs, split by section. The search box loads it the first
// time it is opened.
import type { APIRoute } from "astro";
import { orderedDocs } from "../../lib/docs";
import { searchEntries } from "../../lib/docs-search";

export const GET: APIRoute = async () => Response.json(searchEntries(await orderedDocs()));

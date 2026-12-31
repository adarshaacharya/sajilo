import { defineCollection, z } from "astro:content";
import { glob } from "astro/loaders";

/**
 * The docs: one Markdown file per page in `src/content/docs/`. The file name is
 * the URL (`install-windows.md` → `/docs/install-windows`).
 */
const docs = defineCollection({
  loader: glob({ pattern: "**/*.md", base: "./src/content/docs" }),
  schema: z.object({
    title: z.string(),
    /** One sentence, for search results and link previews. */
    description: z.string(),
    /** The sidebar group the page sits in; see `SECTIONS` in `lib/docs.ts`. */
    section: z.enum(["start", "features", "help"]),
    /** Position within its section, smallest first. */
    order: z.number(),
    /** Shorter name for the sidebar, when the title is long. */
    nav: z.string().optional(),
    /**
     * The app screen to show beside the page, as the app's own route
     * (`/weather`, `/settings`). The real app renders it from the showcase
     * recording, so it never goes out of date. Omit for pages about the
     * computer rather than the app, like installing.
     */
    screen: z.string().optional(),
    /**
     * Sections that used to be on this page, by the "#" they had, and where
     * each one is now, so links people already shared still arrive.
     */
    moved: z.record(z.string(), z.string()).optional(),
    /** About Sajilo Assistant: says so while the released app doesn't have it. */
    assistant: z.boolean().optional(),
    /** Questions to try in the assistant's own window, above the text. */
    tryAsking: z.array(z.string()).nonempty().optional(),
    /** Words people search for that the page answers but doesn't use. */
    also: z.array(z.string()).optional(),
  }),
});

export const collections = { docs };

/**
 * Who makes Sajilo, as structured data, shared by every page that describes
 * the app. "Sajilo" is an everyday Nepali word ("easy") that many businesses
 * also use, so search engines need help telling this Sajilo apart: one
 * Organization with the same name, logo and profile links everywhere.
 */

export const SITE = "https://sajilo.fyi";

/** The picture shown when a page is shared, 1200×630. */
export interface Card {
  image: string;
  alt: string;
}

/** `bun run og` draws it, under a new name each time, so that nobody is served
 * an older one. */
export const SITE_CARD: Card = {
  image: `${SITE}/assets/og-c3c663a6.png`,
  alt: "Sajilo: Nepal, in your menu bar. The app open on today's Nepali date, with its rashifal, NEPSE, weather and radio screens behind.",
};

/** `bun run og assistant` draws it. */
export const ASSISTANT_CARD: Card = {
  image: `${SITE}/assets/og-assistant-8201e50a.png`,
  alt: "Sajilo Assistant: Now your computer understands Nepali. “रेडियो नेपाल बजाऊ” in the assistant's window, and Radio Nepal playing, before the Himalaya at sunset.",
};

export const author = { "@type": "Person", name: "Adarsha Acharya", url: "https://adarsha.dev" };

/**
 * Every profile Sajilo has elsewhere on the web. Search engines match these
 * against the pages that link back to sajilo.fyi, so add each new listing
 * (Product Hunt, AlternativeTo, a YouTube channel, a social account) here as
 * soon as it goes live.
 */
export const sameAs = ["https://github.com/adarshaacharya/sajilo"];

export const organizationLd = {
  "@context": "https://schema.org",
  "@type": "Organization",
  "@id": `${SITE}/#organization`,
  name: "Sajilo",
  alternateName: ["सजिलो", "Sajilo Patro", "Sajilo app"],
  url: `${SITE}/`,
  logo: `${SITE}/assets/icon.png`,
  email: "contact@sajilo.fyi",
  description: "Sajilo makes a free, open-source Nepali calendar (patro) app for Mac, Windows and Linux.",
  founder: author,
  sameAs,
};

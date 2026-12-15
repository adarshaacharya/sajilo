/**
 * Who makes Sajilo, as structured data, shared by every page that describes
 * the app. "Sajilo" is an everyday Nepali word ("easy") that many businesses
 * also use, so search engines need help telling this Sajilo apart: one
 * Organization with the same name, logo and profile links everywhere.
 */

export const SITE = "https://sajilo.fyi";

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

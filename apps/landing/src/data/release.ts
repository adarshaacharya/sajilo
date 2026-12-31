import releases from "./releases.json";

/** The first published release that has Sajilo Assistant: 1.0 or later. A draft
 * has no date yet, and nobody can download it. A pre-release is for trying it
 * out: the download buttons don't lead to it. */
const first = releases
  .filter(
    ({ version, publishedAt, prerelease }) =>
      publishedAt && !prerelease && Number(version.match(/^v?(\d+)\./)?.[1]) >= 1,
  )
  .at(-1);

/** Whether the released app has Sajilo Assistant. Until it does, its page and
 * its docs page say that it comes with Sajilo 1.0, its page has no download
 * button, and the privacy policy and the terms say that it isn't in the app
 * yet. Nobody has to turn this on: every build of the site asks GitHub what is
 * released. */
export const ASSISTANT_IS_OUT = first !== undefined;

/** The day it came out, in Nepal, as the policies write it. */
export const ASSISTANT_OUT_ON =
  first &&
  new Date(first.publishedAt).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "long",
    year: "numeric",
    timeZone: "Asia/Kathmandu",
  });

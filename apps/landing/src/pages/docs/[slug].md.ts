// Every docs page as plain Markdown, at its own address plus `.md`. The copy
// button on the page reads it, and so can anything that would rather not parse
// HTML.
import type { APIRoute } from "astro";
import { type Doc, docMarkdown, orderedDocs } from "../../lib/docs";

export async function getStaticPaths() {
  const docs = await orderedDocs();
  return docs.map((doc) => ({ params: { slug: doc.id }, props: { doc } }));
}

export const GET: APIRoute<{ doc: Doc }> = ({ props }) =>
  new Response(docMarkdown(props.doc), {
    headers: { "Content-Type": "text/markdown; charset=utf-8" },
  });

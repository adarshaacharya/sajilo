/**
 * Gives every fold in the docs an id made from its label, so search (and a
 * shared link) can go straight to "There's no flag" and open it.
 *
 * A rehype plugin, run before Markdown's own HTML is parsed: a fold is still
 * the raw `<details>` and `<summary>` lines it was written as.
 */
const slug = (label) =>
  label
    .toLowerCase()
    .replace(/<[^>]+>|&\w+;/g, "")
    .replace(/[^\p{L}\p{N}\s-]/gu, "")
    .trim()
    .replace(/\s+/g, "-");

export default function foldIds() {
  return (tree) => {
    const taken = new Set();
    const visit = (node, enter) => {
      enter(node);
      for (const child of node.children ?? []) visit(child, enter);
    };
    visit(tree, (node) => {
      if (node.properties?.id) taken.add(node.properties.id);
    });
    visit(tree, (node) => {
      if (node.type !== "raw") return;
      node.value = node.value.replace(/<details>(\s*<summary>(.*?)<\/summary>)/g, (_, summary, label) => {
        const base = slug(label);
        let id = base;
        for (let n = 1; taken.has(id); n++) id = `${base}-${n}`;
        taken.add(id);
        return `<details id="${id}">${summary}`;
      });
    });
  };
}

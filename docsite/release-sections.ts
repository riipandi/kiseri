// Rehype plugin for the release notes page only. The Markdown stays one `##` per release; this
// groups each release (the `##` and everything up to the next one) into a `<section class="release">`
// with a meta block (the version, its date, a badge) beside the body, so CSS can lay the meta out as a
// sticky column. It only reads and reorders the tree; it adds no content except the badge text.

type Node = {
  type: string;
  tagName?: string;
  value?: string;
  properties?: Record<string, unknown>;
  children?: Node[];
};

const element = (tagName: string, className: string[], children: Node[] = []): Node => ({
  type: 'element',
  tagName,
  properties: { className },
  children,
});

const textOf = (node: Node): string =>
  node.type === 'text' ? (node.value ?? '') : (node.children ?? []).map(textOf).join('');

// A paragraph whose only content is one `<em>`: the date line under a release heading.
const isDateLine = (node: Node) => {
  const kids = (node.children ?? []).filter((c) => !(c.type === 'text' && !c.value?.trim()));
  return node.type === 'element' && node.tagName === 'p' && kids.length === 1 && kids[0].tagName === 'em';
};

export function releaseSections() {
  return (tree: Node, file: { path?: string }) => {
    if (!/[\\/]releases\.md$/.test(String(file.path ?? ''))) return;

    const out: Node[] = [];
    let meta: Node | undefined;
    let body: Node | undefined;
    let hasDate = false;
    let seenRelease = false;

    for (const node of tree.children ?? []) {
      if (node.type === 'element' && node.tagName === 'h2') {
        const unreleased = textOf(node).includes('Unreleased');
        const badge = element(
          'span',
          ['release__badge', unreleased ? 'release__badge--unreleased' : 'release__badge--latest'],
          [],
        );
        // The first published release is the latest; Unreleased always sits above it.
        const label = unreleased ? 'Unreleased' : seenRelease ? '' : 'Latest';
        if (!unreleased) seenRelease = true;
        badge.children = label ? [{ type: 'text', value: label }] : [];
        meta = element('div', ['release__meta'], [node]);
        body = element('div', ['release__body']);
        hasDate = false;
        out.push(element('section', ['release'], [meta, body]));
        if (label) (meta.children as Node[]).push(badge);
        continue;
      }
      if (!meta || !body) {
        out.push(node);
        continue;
      }
      if (!hasDate && isDateLine(node)) {
        node.properties = { className: ['release__date'] };
        // The date goes between the version and the badge.
        (meta.children as Node[]).splice(1, 0, node);
        hasDate = true;
        continue;
      }
      (body.children as Node[]).push(node);
    }
    tree.children = out;
  };
}

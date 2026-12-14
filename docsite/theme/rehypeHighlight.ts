import { codeFenceToHast, getCodeFenceTitle } from '@tanstack/highlight/markdown';
import { highlighter } from './highlight';

interface HastNode {
  type?: string;
  tagName?: string;
  value?: string;
  properties?: Record<string, unknown>;
  data?: { meta?: unknown };
  children?: HastNode[];
}

const text = (node: HastNode): string =>
  node.type === 'text' ? (node.value ?? '') : (node.children ?? []).map(text).join('');

function classNames(node: HastNode): string[] {
  const value = node.properties?.className;
  return Array.isArray(value) ? value.filter((v): v is string => typeof v === 'string') : [];
}

// Replaces a `pre > code` with the highlighter's tree. The props Rspress's code-block chrome reads
// (`lang`, `title`) go on the `pre`; the language comes from the fence and the title from its
// `title="..."` meta. In `.md` files the meta reaches the tree as a `metastring` property.
function highlightPre(pre: HastNode): HastNode | undefined {
  const code = (pre.children ?? []).find((child) => child.tagName === 'code');
  if (!code) return undefined;
  const lang = classNames(code)
    .find((name) => name.startsWith('language-'))
    ?.slice('language-'.length);
  const meta = String(code.data?.meta ?? code.properties?.metastring ?? '') || undefined;
  const out = codeFenceToHast({ code: text(code), lang, meta }, highlighter);
  const title = getCodeFenceTitle(meta);
  const { dataTitle: _dataTitle, ...properties } = out.properties ?? {};
  return { ...out, properties: { ...properties, lang: lang ?? 'text', ...(title ? { title } : {}) } };
}

function walk(node: HastNode) {
  const children = node.children;
  if (!children) return;
  children.forEach((child, index) => {
    if (child.tagName !== 'pre') return walk(child);
    const highlighted = highlightPre(child);
    if (highlighted) children[index] = highlighted;
  });
}

export function rehypeHighlight() {
  return (tree: HastNode) => walk(tree);
}

// Fails when the English and Indonesian docs drift apart: a page in one language only, a code block
// that differs, a sidebar entry that differs beyond its label, or home-copy modules with other shapes.
// A page listed in `english-only.json` is the exception: it exists in English only, and the theme serves it under
// the other language's route (`english-only.ts`), so the check fails if the other language has a copy of it.
// No dependency; run from anywhere: `node docsite/scripts/check-locales.mjs`.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.join(path.dirname(fileURLToPath(import.meta.url)), '..');
const problems = [];
const fail = (message) => problems.push(message);

const walk = (dir, base = dir) =>
  fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const full = path.join(dir, entry.name);
    return entry.isDirectory() ? walk(full, base) : [path.relative(base, full)];
  });

// Fenced blocks in order, each as info string plus text, so a changed fence or character shows up.
const fences = (text) => {
  const blocks = [];
  let open = null;
  for (const line of text.split('\n')) {
    const match = line.match(/^(\s*)(`{3,}|~{3,})(.*)$/);
    if (!open) {
      if (match) open = { char: match[2][0], size: match[2].length, info: match[3].trim(), body: [] };
    } else if (match && match[2][0] === open.char && match[2].length >= open.size && !match[3].trim()) {
      blocks.push(`${open.info}\n${open.body.join('\n')}`);
      open = null;
    } else {
      open.body.push(line);
    }
  }
  return blocks;
};

// A sidebar or nav file without its labels, texts, and activeMatch (which carries the language): names, types, and links must match.
const skeleton = (value) =>
  JSON.stringify(value, (key, v) => (['label', 'text', 'activeMatch'].includes(key) ? undefined : v));

const englishOnly = JSON.parse(fs.readFileSync(path.join(root, 'english-only.json'), 'utf8'));

const docsDir = path.join(root, 'docs');
for (const version of fs.readdirSync(docsDir, { withFileTypes: true }).filter((e) => e.isDirectory())) {
  const en = path.join(docsDir, version.name, 'en');
  const id = path.join(docsDir, version.name, 'id');
  const enFiles = fs.existsSync(en) ? walk(en) : [];
  const idFiles = fs.existsSync(id) ? walk(id) : [];
  for (const file of fs.existsSync(en) ? englishOnly : []) {
    if (!enFiles.includes(file)) fail(`${version.name}: english-only.json lists ${file}, which has no English page`);
    if (idFiles.includes(file)) fail(`${version.name}: ${file} is English only (english-only.json) but has an Indonesian copy; delete it, or take it off the list`);
  }
  for (const file of enFiles) if (!idFiles.includes(file) && !englishOnly.includes(file)) fail(`${version.name}: ${file} has no Indonesian page`);
  for (const file of idFiles) if (!enFiles.includes(file)) fail(`${version.name}: ${file} has no English page`);
  for (const file of enFiles.filter((f) => idFiles.includes(f))) {
    const enText = fs.readFileSync(path.join(en, file), 'utf8');
    const idText = fs.readFileSync(path.join(id, file), 'utf8');
    if (/\.mdx?$/.test(file)) {
      const a = fences(enText);
      const b = fences(idText);
      if (a.length !== b.length) fail(`${version.name}/${file}: ${a.length} code blocks in English, ${b.length} in Indonesian`);
      else a.forEach((block, i) => block !== b[i] && fail(`${version.name}/${file}: code block ${i + 1} differs`));
    }
    if (/\.json$/.test(file) && skeleton(JSON.parse(enText)) !== skeleton(JSON.parse(idText))) {
      fail(`${version.name}/${file}: entries differ beyond their labels`);
    }
    // The sidebar and the footer's columns are built from the sections, so a header with nothing under it,
    // two dividers in a row, or a trailing divider would render an empty section.
    if (path.basename(file) === '_meta.json') {
      const bare = (entry) => (typeof entry === 'string' ? 'page' : entry.type);
      for (const [lang, text] of [['English', enText], ['Indonesian', idText]]) {
        const types = JSON.parse(text).map(bare);
        types.forEach((type, i) => {
          const next = types[i + 1];
          if (type === 'section-header' && (next === undefined || next === 'divider' || next === 'section-header')) fail(`${version.name}/${file} (${lang}): a section header with nothing under it`);
          if (type === 'divider' && (next === undefined || next === 'divider')) fail(`${version.name}/${file} (${lang}): a divider with nothing after it`);
        });
      }
    }
  }
}

// The two copy modules are plain object literals, so a data: URL loads them without a TypeScript step.
const loadCopy = async (lang) => {
  const source = fs.readFileSync(path.join(root, 'theme/home-copy', `${lang}.ts`), 'utf8');
  const code = source.replace('export const copy =', 'export default');
  return (await import(`data:text/javascript;base64,${Buffer.from(code).toString('base64')}`)).default;
};

const compare = (a, b, where) => {
  if (Array.isArray(a) !== Array.isArray(b) || typeof a !== typeof b) return fail(`home-copy ${where}: another shape`);
  if (Array.isArray(a)) {
    if (a.length !== b.length) fail(`home-copy ${where}: ${a.length} items in English, ${b.length} in Indonesian`);
    a.forEach((item, i) => i < b.length && compare(item, b[i], `${where}[${i}]`));
  } else if (a && typeof a === 'object') {
    const keys = new Set([...Object.keys(a), ...Object.keys(b)]);
    for (const key of keys) {
      if (!(key in a) || !(key in b)) fail(`home-copy ${where}.${key}: missing in ${key in a ? 'Indonesian' : 'English'}`);
      else compare(a[key], b[key], `${where}.${key}`);
    }
  } else if (/href$/i.test(where) || typeof a !== 'string') {
    if (a !== b) fail(`home-copy ${where}: ${JSON.stringify(a)} is ${JSON.stringify(b)} in Indonesian`);
  }
};
compare(await loadCopy('en'), await loadCopy('id'), 'copy');

if (problems.length) {
  console.error(problems.map((p) => `- ${p}`).join('\n'));
  process.exit(1);
}
console.log('locales match');

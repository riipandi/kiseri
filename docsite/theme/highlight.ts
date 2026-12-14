import { createHighlighter } from '@tanstack/highlight/core';
import { json } from '@tanstack/highlight/languages/json';
import { plaintext } from '@tanstack/highlight/languages/plaintext';
import { rust } from '@tanstack/highlight/languages/rust';
import { shell } from '@tanstack/highlight/languages/shell';
import { sql } from '@tanstack/highlight/languages/sql';
import { toml } from '@tanstack/highlight/languages/toml';

// The one highlighter of the site. The build (through `rehypeHighlight`) and the home page (in
// the browser and during prerendering) import this same instance, so the markup is identical.
// Only the languages the pages use are registered; `text`, an unknown language, and a fence
// without a language fall back to `plaintext`, which has no grammar.
export const highlighter = createHighlighter({
  languages: [json, plaintext, rust, shell, sql, toml],
});

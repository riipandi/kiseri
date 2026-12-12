import { defineConfig } from '@rspress/core';

export default defineConfig({
  root: 'docs',
  title: 'Kiseri',
  description:
    'A SQL query builder for Rust. You build queries with method chains, kiseri turns them into a tree, and a dialect compiles that tree to SQL with bound parameters.',
  // The site is served under the repository name on GitHub Pages; the origin makes the sitemap absolute.
  siteOrigin: 'https://riipandi.github.io',
  base: '/kiseri/',
  themeConfig: {
    socialLinks: [{ icon: 'github', mode: 'link', content: 'https://github.com/riipandi/kiseri' }],
    editLink: { docRepoBaseUrl: 'https://github.com/riipandi/kiseri/tree/main/docsite/docs' },
  },
});

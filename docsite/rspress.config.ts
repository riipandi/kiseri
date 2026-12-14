import { defineConfig } from '@rspress/core';
import { rehypeHighlight } from './theme/rehypeHighlight';

const origin = 'https://riipandi.github.io';
const base = '/kiseri/';
const description =
  'A runtime-agnostic, database-agnostic SQL query builder for Rust. You build queries with method chains, kiseri turns them into a tree, and a dialect compiles that tree to SQL with bound parameters.';

export default defineConfig({
  root: 'docs',
  title: 'Kiseri',
  description,
  // The site is served under the repository name on GitHub Pages; the origin makes the sitemap absolute.
  siteOrigin: origin,
  base,
  icon: '/favicon.svg',
  logo: { light: '/logo.svg', dark: '/logo-dark.svg', width: 28, height: 28 },
  logoText: 'Kiseri',
  head: [
    ['link', { rel: 'icon', href: `${base}favicon.ico`, sizes: '48x48' }],
    ['link', { rel: 'apple-touch-icon', href: `${base}apple-touch-icon.png` }],
    ['link', { rel: 'manifest', href: `${base}site.webmanifest` }],
    ['meta', { name: 'theme-color', content: '#0b0f14' }],
    ['meta', { property: 'og:type', content: 'website' }],
    ['meta', { property: 'og:site_name', content: 'Kiseri' }],
    ['meta', { property: 'og:description', content: description }],
    // Social crawlers need an absolute URL.
    ['meta', { property: 'og:image', content: `${origin}${base}og.png` }],
    ['meta', { property: 'og:image:width', content: '1200' }],
    ['meta', { property: 'og:image:height', content: '630' }],
    ['meta', { property: 'og:image:alt', content: 'Kiseri: a SQL query builder for Rust' }],
    ['meta', { name: 'twitter:card', content: 'summary_large_image' }],
  ],
  markdown: {
    rehypePlugins: [rehypeHighlight],
    // Rspress always runs Shiki before the plugins above. With no language loaded, no lazy
    // loading, and no default language, it matches no block and leaves them for rehypeHighlight.
    shiki: { langs: [], lazy: false, defaultLanguage: undefined },
  },
  themeConfig: {
    socialLinks: [{ icon: 'github', mode: 'link', content: 'https://github.com/riipandi/kiseri' }],
    editLink: { docRepoBaseUrl: 'https://github.com/riipandi/kiseri/tree/main/docsite/docs' },
  },
});

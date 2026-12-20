import { defineConfig } from '@rspress/core';
import { transformerCompatibleMetaHighlight } from '@rspress/core/shiki-transformers';
import { releaseSections } from './release-sections';
import { englishOnlyPages } from './english-only';
import englishOnly from './english-only.json' with { type: 'json' };

const origin = 'https://riipandi.github.io';
const base = '/kiseri/';
const version = { default: '0.x', versions: ['0.x'] };
const locales = [
  { lang: 'en', label: 'English' },
  { lang: 'id', label: 'Bahasa Indonesia' },
];
const description =
  'A runtime-agnostic, database-agnostic SQL query builder for Rust. You build queries with method chains, Kiseri turns them into a tree, and a dialect compiles that tree to SQL with bound parameters.';
const descriptionId =
  'Query builder SQL untuk Rust yang netral soal runtime dan database. Kamu menyusun query dengan method chain, Kiseri mengubahnya menjadi tree, dan sebuah dialect mengompilasi tree itu menjadi SQL dengan parameter yang di-bind.';

export default defineConfig({
  builderConfig: {
    // Only the latin subset of each family (normal style) is needed for the first paint, so only those two files
    // are preloaded; the other subsets load on demand when a page uses their characters. Rsbuild writes the hashed
    // URL with the base path, which a hand-written link could not.
    performance: {
      preload: { type: 'all-chunks', include: [/(?:geom|jetbrains-mono)-latin-wght-normal\.[^/]*\.woff2$/] },
    },
    html: {
      // Sets the stored width layout (compact or wide) before the first paint, so the page never flashes
      // between the two. Injected through the bundler so the dev server runs it too. theme/DisplaySettings.tsx
      // owns the key and the attribute.
      tags: [
        {
          tag: 'script',
          head: true,
          append: false,
          children: `try{var l=localStorage.getItem('kiseri-layout');document.documentElement.dataset.layout=l==='wide'?'wide':'compact'}catch(e){document.documentElement.dataset.layout='compact'}`,
        },
      ],
    },
  },
  root: 'docs',
  title: 'Kiseri',
  description,
  // The site is served under the repository name on GitHub Pages; the origin makes the sitemap absolute.
  siteOrigin: origin,
  base,
  multiVersion: version,
  lang: 'en',
  locales: locales.map((locale) => ({ ...locale, description: locale.lang === 'en' ? description : descriptionId })),
  plugins: [englishOnlyPages({ files: englishOnly, lang: 'en', locales: locales.map((l) => l.lang), versions: version.versions, defaultVersion: version.default })],
  // A URL opens the language it names; the language switcher is the only way to change it.
  route: { localeRedirect: 'never' },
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
    // Lays the release notes page out as a sticky meta column beside each release.
    rehypePlugins: [releaseSections],
    // The gutter is CSS (a counter on each line), so the copy button copies no numbers. index.css
    // hides it for plain-text and shell blocks and for one-line blocks.
    showLineNumbers: true,
    shiki: {
      // Only the languages the pages use, loaded when the build starts; nothing loads in the browser.
      // `text` is a built-in plain language. Anything else falls back to plain text and keeps the chrome.
      langs: ['rust', 'sql', 'toml', 'json', 'shell'],
      lazy: false,
      fallbackLanguage: 'txt',
      // Turns the `{2,4-6}` in a fence's meta into highlighted lines.
      transformers: [transformerCompatibleMetaHighlight()],
    },
  },
  themeConfig: {
    // Runs the theme switch inside a View Transition; assets/motion.css turns Rspress's circular reveal into a short cross-fade.
    enableAppearanceAnimation: true,
    socialLinks: [{ icon: 'github', mode: 'link', content: 'https://github.com/riipandi/kiseri' }],
    editLink: { docRepoBaseUrl: 'https://github.com/riipandi/kiseri/tree/main/docsite/docs' },
  },
});

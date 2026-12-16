import fs from 'node:fs';
import path from 'node:path';
import type { RspressPlugin } from '@rspress/core';

// Pages that exist in English only. Each one is served under every other language's route from the English
// file (`/id/releases` shows `en/releases.md`), so there is one copy to keep and none to drift. The list is
// in `english-only.json`, which `scripts/check-locales.mjs` reads too: it fails when a listed page also
// exists in another language or when the English file is gone.
// `docs/<version>/<default language>/<file>` is the source; the theme's `UntranslatedNotice` says so on the page.
export function englishOnlyPages({ files, lang, locales, versions, defaultVersion }: { files: string[]; lang: string; locales: string[]; versions: string[]; defaultVersion: string }): RspressPlugin {
  return {
    name: 'kiseri-english-only-pages',
    addPages(config) {
      const root = path.resolve(config.root ?? 'docs');
      return versions.flatMap((version) =>
        locales
          .filter((locale) => locale !== lang)
          .flatMap((locale) =>
            files.map((file) => {
              const filepath = path.join(root, version, lang, file);
              if (!fs.existsSync(filepath)) throw new Error(`english-only.json lists ${file}, but ${filepath} does not exist`);
              const prefix = version === defaultVersion ? '' : `/${version}`;
              return { routePath: `${prefix}/${locale}/${file.replace(/\.mdx?$/, '')}`, filepath };
            }),
          ),
      );
    },
  };
}

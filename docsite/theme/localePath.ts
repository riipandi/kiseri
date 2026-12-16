import { useLang } from '@rspress/core/runtime';

const defaultLang = 'en';

// A site path ("/guide/installation#try-the-library") in the language of the page. The default language has
// no URL prefix; any other language is served under `/<lang>`. Rspress's `Link` adds the base but not the language.
export function localePath(path: string, lang: string): string {
  if (lang === defaultLang || !path.startsWith('/')) return path;
  return path === '/' ? `/${lang}/` : `/${lang}${path}`;
}

export function useLocalePath(): (path: string) => string {
  const lang = useLang();
  return (path) => localePath(path, lang);
}

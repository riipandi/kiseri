import { normalizeHrefInRuntime, removeBase, useLang, useLocation, usePage, useSite, useVersion } from '@rspress/core/runtime';

// The current page under another language or version, as a site path. Rspress prefixes the URL with the
// version (unless it is the default) and then the language (unless it is the default), so both are swapped
// out together. Rspress's own switchers do the same, but only the default version's entry drops a segment
// it should keep in 2.2.0, which is why the header does not reuse them.
export function useSwitchRoute() {
  const lang = useLang();
  const version = useVersion();
  const { site } = useSite();
  const { pathname } = useLocation();
  const { page } = usePage();
  const defaultLang = site.lang || '';
  const defaultVersion = site.multiVersion?.default || '';

  return (target: { lang?: string; version?: string }) => {
    const toLang = target.lang ?? lang;
    const toVersion = target.version ?? version;
    const url = page.pageType === '404' ? '/' : normalizeHrefInRuntime(removeBase(pathname) || '/');
    const parts = url.split('/').filter(Boolean);
    if (version && version !== defaultVersion) parts.shift();
    if (lang !== defaultLang) parts.shift();
    const prefix = [toVersion && toVersion !== defaultVersion ? toVersion : '', toLang !== defaultLang ? toLang : ''].filter(Boolean);
    const rest = parts.join('/').replace(/^index\.html$/, '');
    return `/${[...prefix, rest].filter(Boolean).join('/')}${rest || prefix.length === 0 ? '' : '/'}`;
  };
}

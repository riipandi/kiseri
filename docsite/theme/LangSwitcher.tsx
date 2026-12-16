import { useI18n, useLang, useSite } from '@rspress/core/runtime';
import { Dropdown } from './Dropdown';
import { useSwitchRoute } from './switchRoute';

function GlobeIcon() {
  return (
    <svg viewBox="0 0 24 24" width="18" height="18" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <circle cx="12" cy="12" r="9" />
      <path d="M3 12h18M12 3c2.6 2.6 3.9 5.6 3.9 9s-1.3 6.4-3.9 9c-2.6-2.6-3.9-5.6-3.9-9S9.4 5.6 12 3Z" />
    </svg>
  );
}

// The languages of the site with the link to this page in each; the current one has no link.
export function useLangItems() {
  const lang = useLang();
  const { site } = useSite();
  const switchRoute = useSwitchRoute();
  const locales = Object.values(site.locales || site.themeConfig.locales || {});
  const items = locales.map((locale) => ({
    key: locale.lang,
    text: locale.label,
    lang: locale.lang,
    href: locale.lang === lang ? undefined : switchRoute({ lang: locale.lang }),
  }));
  return { lang, items };
}

// A globe and the short code (EN, ID) in the header; the list names each language in full.
export function LangSwitcher() {
  const t = useI18n();
  const { lang, items } = useLangItems();
  if (items.length < 2) return null;
  const code = lang.toUpperCase();

  return (
    <Dropdown
      className="k-lang"
      label={`${t('navLanguage')} (${code})`}
      items={items}
      trigger={
        <>
          <GlobeIcon />
          <span className="k-lang__code">{code}</span>
        </>
      }
    />
  );
}

import { useI18n, usePage, useSite } from '@rspress/core/runtime';
import type { ReactNode } from 'react';

// The language a page was written in: the language folder in its source path (`0.x/en/releases.md`). A page
// that is served under another language's route from the folder of the language it exists in (the release
// notes, which are English only) differs from `page.lang`.
export function useSourceLang(): { lang: string; sourceLang: string } {
  const { page } = usePage();
  const { site } = useSite();
  const langs = Object.values(site.locales || site.themeConfig.locales || {}).map((locale) => locale.lang);
  const sourceLang = String(page._relativePath ?? '')
    .split('/')
    .find((part) => langs.includes(part));
  return { lang: page.lang, sourceLang: sourceLang ?? page.lang };
}

// A short notice above a page that is shown in another language than the one the reader chose. It appears
// by itself (index.tsx passes it as `beforeDocContent`), so a page that exists in one language only needs no
// markup; the text is `untranslatedNotice` in i18n.json, written in the reader's language.
export function UntranslatedNotice() {
  const t = useI18n();
  const { lang, sourceLang } = useSourceLang();
  if (lang === sourceLang) return null;
  return (
    <p className="k-notice" role="note">
      <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <circle cx="12" cy="12" r="9" />
        <path d="M12 11v5M12 8h.01" />
      </svg>
      <span>{t('untranslatedNotice')}</span>
    </p>
  );
}

// The page's own text is in another language than the page chrome, so it says so: `lang` on the content lets
// a screen reader pick the right voice. `display: contents` keeps it out of the layout.
export function ForeignLanguage({ children }: { children?: ReactNode }) {
  const { lang, sourceLang } = useSourceLang();
  if (lang === sourceLang) return <>{children}</>;
  return (
    <div lang={sourceLang} className="k-foreign">
      {children}
    </div>
  );
}

import { matchNavbar, useI18n, useLocation } from '@rspress/core/runtime';
import { IconClose, IconSmallMenu, Link, SvgWrapper } from '@rspress/core/theme-original';
import { useEffect, useId, useRef, useState } from 'react';
import { ThemeOptions } from './DisplaySettings';
import { GithubLink } from './GithubLink';
import { useLangItems } from './LangSwitcher';
import { useSiteNav } from './siteNav';

// Below 769px the header keeps the logo, the search, and this button. The panel groups what the wide header
// shows inline (the links, the language, the theme, GitHub; the layout choice is for wide screens only), each group under a label. It closes on
// navigation, on Escape (focus returns to the button), when focus leaves it, and when the window grows past the
// breakpoint.
export function MobileMenu() {
  const t = useI18n();
  const { pathname, hash } = useLocation();
  const { primary } = useSiteNav();
  const { items: languages } = useLangItems();
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const panelId = useId();

  useEffect(() => setOpen(false), [pathname, hash]);

  useEffect(() => {
    if (!open) return;
    const wide = window.matchMedia('(min-width: 769px)');
    const onWide = () => wide.matches && setOpen(false);
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      setOpen(false);
      button.current?.focus();
    };
    document.documentElement.classList.add('k-menu-open');
    wide.addEventListener('change', onWide);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.documentElement.classList.remove('k-menu-open');
      wide.removeEventListener('change', onWide);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [open]);

  return (
    <div
      className="k-mobile-menu"
      onBlur={(event) => {
        if (open && !event.currentTarget.contains(event.relatedTarget as Node | null)) setOpen(false);
      }}
    >
      <button ref={button} type="button" className="k-icon-button" aria-label={open ? t('menuClose') : t('menuOpen')} aria-expanded={open} aria-controls={panelId} onClick={() => setOpen(!open)}>
        <SvgWrapper icon={open ? IconClose : IconSmallMenu} width={20} height={20} />
      </button>
      <div id={panelId} className="k-mobile-menu__panel" hidden={!open}>
        <nav aria-labelledby={`${panelId}-nav`}>
          <h2 id={`${panelId}-nav`}>{t('menuNavigate')}</h2>
          <ul>
            {primary.map((item) => (
              <li key={item.link}>
                <Link href={item.link} aria-current={matchNavbar(item, pathname) ? 'page' : undefined}>
                  {item.text}
                </Link>
              </li>
            ))}
          </ul>
        </nav>
        {languages.length > 1 ? (
          <section aria-labelledby={`${panelId}-lang`}>
            <h2 id={`${panelId}-lang`}>{t('navLanguage')}</h2>
            <ul>
              {languages.map((item) => (
                <li key={item.key}>
                  {item.href ? (
                    <Link href={item.href} lang={item.lang} hrefLang={item.lang}>
                      {item.text}
                    </Link>
                  ) : (
                    <span aria-current="true" lang={item.lang}>
                      {item.text}
                    </span>
                  )}
                </li>
              ))}
            </ul>
          </section>
        ) : null}
        <section aria-labelledby={`${panelId}-look`}>
          <h2 id={`${panelId}-look`}>{t('displayTheme')}</h2>
          <div role="group" aria-labelledby={`${panelId}-look`} className="k-mobile-menu__choices">
            <ThemeOptions variant="toggle" />
          </div>
        </section>
        <section aria-labelledby={`${panelId}-links`}>
          <h2 id={`${panelId}-links`}>{t('menuLinks')}</h2>
          <GithubLink className="k-mobile-menu__row" showText />
        </section>
      </div>
    </div>
  );
}

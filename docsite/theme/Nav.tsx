import { matchNavbar, useI18n, useLocation } from '@rspress/core/runtime';
import { Link, NavTitle, Search } from '@rspress/core/theme-original';
import { GithubLink } from './GithubLink';
import { LangSwitcher } from './LangSwitcher';
import { MobileMenu } from './MobileMenu';
import { useSiteNav } from './siteNav';
import { SwitchAppearance } from './SwitchAppearance';
import { VersionSwitcher } from './VersionSwitcher';
import { WidthToggle } from './WidthToggle';

// The header, in the order a reader uses it: the brand and the primary links on the left, then the search
// and one group of tools (language, width, theme, GitHub). It replaces Rspress's `Nav`, which puts the
// language and the links on the right in one row, hides the tools under a hover menu below 1281px, and
// cannot be reached by keyboard in places. The slots Rspress passes (before and after the title and the
// menu) are not used: the structure here is fixed. `.rp-nav` keeps Rspress's sticky bar and its variables.
export function Nav() {
  const t = useI18n();
  const { pathname } = useLocation();
  const { primary } = useSiteNav();

  return (
    <header className="rp-nav">
      <div className="rp-nav__left">
        <NavTitle />
        <VersionSwitcher />
        <nav className="k-nav__links" aria-label={t('navPrimary')}>
          {primary.map((item) => (
            <Link key={item.link} href={item.link} className="k-nav__link" aria-current={matchNavbar(item, pathname) ? 'page' : undefined}>
              {item.text}
            </Link>
          ))}
        </nav>
      </div>
      <div className="rp-nav__right">
        <Search />
        <div className="k-nav__tools">
          <LangSwitcher />
          <WidthToggle />
          <SwitchAppearance />
          <GithubLink className="k-icon-button" />
        </div>
        <MobileMenu />
      </div>
    </header>
  );
}

import { useI18n, withBase } from '@rspress/core/runtime';
import type { CSSProperties } from 'react';
import { Link } from '@rspress/core/theme-original';
import { useLocalePath } from './localePath';
import { useHasSidebar, useSiteNav, type NavSection } from './siteNav';

const repo = 'https://github.com/riipandi/kiseri';

// A section with this many links or more flows into two columns over two tracks, so its height matches the
// others. The links are still the sidebar's; only the layout depends on how many there are.
const LONG_SECTION = 7;
const isLong = (section: NavSection) => section.links.length >= LONG_SECTION;

function Brand({ tagline }: { tagline?: boolean }) {
  const t = useI18n();
  const path = useLocalePath();
  return (
    <div className="k-sitefooter__brand">
      <Link href={path('/')} className="k-sitefooter__logo" aria-label={t('footerHome')}>
        <img src={withBase('/logo.svg')} alt="" width="24" height="24" className="k-sitefooter__logo-light" />
        <img src={withBase('/logo-dark.svg')} alt="" width="24" height="24" className="k-sitefooter__logo-dark" />
        Kiseri
      </Link>
      {tagline ? <p>{t('footerTagline')}</p> : null}
    </div>
  );
}

// The legal line is the same in every language and sits centered under every variant of the footer.
function Legal() {
  return (
    <div className="k-sitefooter__legal">
      <p>
        Copyright &copy; 2026 Aris Ripandi &amp; Kiseri contributors. Licensed under <a href={`${repo}/blob/main/LICENSE-MIT`}>MIT</a> or{' '}
        <a href={`${repo}/blob/main/LICENSE-APACHE`}>Apache-2.0</a>, at your option.
      </p>
    </div>
  );
}

// Every page type has one, passed as the `bottom` slot, so its edges follow the same container as the header
// and the docs. A page with a sidebar already carries the full navigation, so it gets a slim footer: the brand,
// the header's links, and the legal line. The home page, the release notes, and the 404 page have no sidebar
// and get the columns, one per section of the guide's sidebar. Both read their links from `useSiteNav`.
export function SiteFooter() {
  const t = useI18n();
  const { primary, sections, extra, github } = useSiteNav();
  const slim = useHasSidebar();
  const githubLink = github ? (
    <a href={github} target="_blank" rel="noopener noreferrer">
      {t('footerGithub')}
    </a>
  ) : null;

  if (slim) {
    return (
      <footer className="k-sitefooter k-sitefooter--slim">
        <div className="k-sitefooter__main">
          <Brand />
          <nav className="k-sitefooter__links" aria-label={t('footerNav')}>
            {primary.map((item) => (
              <Link key={item.link} href={item.link}>
                {item.text}
              </Link>
            ))}
            {githubLink}
          </nav>
        </div>
        <Legal />
      </footer>
    );
  }

  return (
    <footer className="k-sitefooter">
      <div className="k-sitefooter__main">
        <div>
          <Brand tagline />
          <ul className="k-sitefooter__extra">
            {extra.map((item) => (
              <li key={item.link}>
                <Link href={item.link}>{item.text}</Link>
              </li>
            ))}
            {githubLink ? <li>{githubLink}</li> : null}
          </ul>
        </div>
        <nav className="k-sitefooter__cols" aria-label={t('footerNav')} style={{ '--k-cols': sections.length + sections.filter(isLong).length } as CSSProperties}>
          {sections.map((section) => (
            <div key={section.title} className={isLong(section) ? 'k-sitefooter__col k-sitefooter__col--long' : 'k-sitefooter__col'}>
              <h2>{section.title}</h2>
              <ul>
                {section.links.map((item) => (
                  <li key={item.link}>
                    <Link href={item.link}>{item.text}</Link>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </nav>
      </div>
      <Legal />
    </footer>
  );
}

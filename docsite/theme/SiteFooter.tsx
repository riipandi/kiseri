import { useFrontmatter, useI18n, usePage, withBase } from '@rspress/core/runtime';
import { Link } from '@rspress/core/theme-original';
import { useLocalePath } from './localePath';
import { useSiteNav } from './siteNav';

const repo = 'https://github.com/riipandi/kiseri';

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
  const { page } = usePage();
  const { frontmatter } = useFrontmatter();
  const { primary, sections, extra, github } = useSiteNav();
  const slim = page.pageType === 'doc' && frontmatter?.sidebar !== false;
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
        <nav className="k-sitefooter__cols" aria-label={t('footerNav')}>
          {sections.map((section) => (
            <div key={section.title} className="k-sitefooter__col">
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

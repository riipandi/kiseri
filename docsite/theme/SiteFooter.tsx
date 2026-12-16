import { useI18n, withBase } from '@rspress/core/runtime';
import { Link } from '@rspress/core/theme-original';
import { useLocalePath } from './localePath';

const repo = 'https://github.com/riipandi/kiseri';

// Each link is [i18n key, site path]; the language is added to the path when it renders.
const columns = [
  {
    title: 'footerGuide',
    links: [
      ['footerIntroduction', '/guide/introduction'],
      ['footerInstallation', '/guide/installation'],
      ['footerQueryBuilder', '/guide/query-builder'],
      ['footerMigrations', '/guide/migrations'],
    ],
  },
  {
    title: 'footerExplore',
    links: [
      ['footerCli', '/guide/cli'],
      ['footerLlms', '/guide/working-with-llms'],
      ['footerComparison', '/guide/comparison'],
    ],
  },
  {
    title: 'footerProject',
    links: [
      ['footerReleases', '/releases'],
      ['footerRoadmap', '/guide/roadmap'],
      ['footerContributing', '/guide/contributing'],
    ],
  },
] as const;

// Shared by every page type, so its edges follow the same container as the header and the docs.
export function SiteFooter() {
  const t = useI18n();
  const path = useLocalePath();
  return (
    <footer className="k-sitefooter">
      <div className="k-sitefooter__main">
        <div className="k-sitefooter__brand">
          <Link href={path('/')} className="k-sitefooter__logo" aria-label={t('footerHome')}>
            <img src={withBase('/logo.svg')} alt="" width="24" height="24" className="k-sitefooter__logo-light" />
            <img src={withBase('/logo-dark.svg')} alt="" width="24" height="24" className="k-sitefooter__logo-dark" />
            Kiseri
          </Link>
          <p>{t('footerTagline')}</p>
        </div>
        <nav className="k-sitefooter__cols" aria-label={t('footerNav')}>
          {columns.map((col) => (
            <div key={col.title} className="k-sitefooter__col">
              <h2>{t(col.title)}</h2>
              <ul>
                {col.links.map(([label, href]) => (
                  <li key={href}>
                    <Link href={path(href)}>{t(label)}</Link>
                  </li>
                ))}
                {col.title === 'footerProject' ? (
                  <li>
                    <a href={repo} target="_blank" rel="noopener noreferrer">
                      {t('footerGithub')}
                    </a>
                  </li>
                ) : null}
              </ul>
            </div>
          ))}
        </nav>
      </div>
      <div className="k-sitefooter__legal">
        <p>
          Copyright &copy; 2026 Aris Ripandi &amp; Kiseri contributors. Licensed under <a href={`${repo}/blob/main/LICENSE-MIT`}>MIT</a> or{' '}
          <a href={`${repo}/blob/main/LICENSE-APACHE`}>Apache-2.0</a>, at your option.
        </p>
      </div>
    </footer>
  );
}

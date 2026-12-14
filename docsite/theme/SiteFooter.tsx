import { withBase } from '@rspress/core/runtime';
import { Link } from '@rspress/core/theme-original';

const repo = 'https://github.com/riipandi/kiseri';

const columns = [
  {
    title: 'Guide',
    links: [
      ['Introduction', '/guide/introduction'],
      ['Installation', '/guide/installation'],
      ['Query builder', '/guide/query-builder'],
      ['Migrations', '/guide/migrations'],
      ['The Kiseri command', '/guide/cli'],
    ],
  },
  {
    title: 'Compare',
    links: [
      ['Hand-written SQL', '/guide/comparison/raw-sql'],
      ['SQLx', '/guide/comparison/sqlx'],
      ['SeaQuery', '/guide/comparison/sea-query'],
      ['Diesel', '/guide/comparison/diesel'],
    ],
  },
  {
    title: 'Project',
    links: [
      ['Release notes', '/releases'],
      ['Roadmap', '/guide/roadmap'],
      ['Contributing', '/guide/contributing'],
      ['Acknowledgements', '/guide/introduction#acknowledgements'],
    ],
  },
] as const;

// Shared by every page type, so its edges follow the same container as the header and the docs.
export function SiteFooter() {
  return (
    <footer className="k-sitefooter">
      <div className="k-sitefooter__main">
        <div className="k-sitefooter__brand">
          <Link href="/" className="k-sitefooter__logo" aria-label="Kiseri home">
            <img src={withBase('/logo.svg')} alt="" width="24" height="24" className="k-sitefooter__logo-light" />
            <img src={withBase('/logo-dark.svg')} alt="" width="24" height="24" className="k-sitefooter__logo-dark" />
            Kiseri
          </Link>
          <p>A runtime-agnostic, database-agnostic SQL query builder for Rust.</p>
        </div>
        <nav className="k-sitefooter__cols" aria-label="Footer">
          {columns.map((col) => (
            <div key={col.title} className="k-sitefooter__col">
              <h2>{col.title}</h2>
              <ul>
                {col.links.map(([label, href]) => (
                  <li key={href}>
                    <Link href={href}>{label}</Link>
                  </li>
                ))}
                {col.title === 'Project' ? (
                  <li>
                    <a href={repo} target="_blank" rel="noopener noreferrer">
                      GitHub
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
          Licensed under <a href={`${repo}/blob/main/LICENSE-MIT`}>MIT</a> or{' '}
          <a href={`${repo}/blob/main/LICENSE-APACHE`}>Apache-2.0</a>, at your option.
        </p>
      </div>
    </footer>
  );
}

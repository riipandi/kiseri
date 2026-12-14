import { useFrontmatter } from '@rspress/core/runtime';
import { Link } from '@rspress/core/theme-original';
import type { ReactNode } from 'react';

interface Action {
  theme?: 'brand' | 'alt';
  text: string;
  link: string;
}

interface Feature {
  title: string;
  details: string;
  status: string;
}

const installRows = [
  ['Homebrew', 'brew install riipandi/tap/kiseri'],
  ['cargo-binstall', 'cargo binstall kiseri-cli'],
  ['cargo install', 'cargo install kiseri-cli'],
] as const;

const repo = 'https://github.com/riipandi/kiseri';

// Token helpers: one class per token kind, colored in home.css.
const K = ({ children }: { children: ReactNode }) => <span className="k-tok-kw">{children}</span>;
const S = ({ children }: { children: ReactNode }) => <span className="k-tok-str">{children}</span>;
const F = ({ children }: { children: ReactNode }) => <span className="k-tok-fn">{children}</span>;
const P = ({ children }: { children: ReactNode }) => <span className="k-tok-punct">{children}</span>;
const V = ({ children }: { children: ReactNode }) => <span className="k-tok-param">{children}</span>;

function RustExample() {
  return (
    <code>
      <K>let</K> wizards <P>=</P> db{'\n'}
      {'    '}
      <P>.</P>
      <F>select_from</F>
      <P>(</P>
      <S>"wizard as w"</S>
      <P>)</P>
      {'\n    '}
      <P>.</P>
      <F>inner_join</F>
      <P>(</P>
      <S>"house as h"</S>
      <P>,</P> <S>"h.id"</S>
      <P>,</P> <S>"w.house_id"</S>
      <P>)</P>
      {'\n    '}
      <P>.</P>
      <F>select</F>
      <P>([</P>
      <S>"w.first_name"</S>
      <P>,</P> <S>"h.name as house"</S>
      <P>])</P>
      {'\n    '}
      <P>.</P>
      <F>and_where</F>
      <P>(</P>
      <S>"h.name"</S>
      <P>,</P> <S>"="</S>
      <P>,</P> <S>"Gryffindor"</S>
      <P>)</P>
      {'\n    '}
      <P>.</P>
      <F>order_by</F>
      <P>(</P>
      <S>"w.first_name"</S>
      <P>)</P>
      {'\n    '}
      <P>.</P>
      <F>compile</F>
      <P>()?;</P>
    </code>
  );
}

function SqlExample() {
  return (
    <code>
      <K>select</K> "w"."first_name", "h"."name" <K>as</K> "house" <K>from</K> "wizard" <K>as</K> "w" <K>inner join</K>{' '}
      "house" <K>as</K> "h" <K>on</K> "h"."id" = "w"."house_id" <K>where</K> "h"."name" = <V>$1</V> <K>order by</K>{' '}
      "w"."first_name"
    </code>
  );
}

function Arrow() {
  return (
    <svg viewBox="0 0 16 16" width="16" height="16" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M3 8h10M9 4l4 4-4 4" />
    </svg>
  );
}

function QueryTree() {
  const rows = [
    [34, 'from wizard as w'],
    [108, 'inner join house as h'],
    [192, 'where h.name = $1'],
    [266, 'order by w.first_name'],
  ] as const;
  return (
    <svg className="k-tree" viewBox="0 0 400 300" role="presentation" aria-hidden="true">
      {rows.map(([y]) => (
        <path key={y} d={`M30 150H100V${y}H182`} />
      ))}
      <circle cx="30" cy="150" r="6" className="k-tree__root" />
      <text x="30" y="132" className="k-tree__label k-tree__label--root" textAnchor="start">
        select
      </text>
      {rows.map(([y, label]) => (
        <g key={label}>
          <circle cx="182" cy={y} r="4.5" className="k-tree__node" />
          <text x="198" y={y + 4.5} className="k-tree__label">
            {label}
          </text>
        </g>
      ))}
    </svg>
  );
}

function HomeMarkdown({ frontmatter }: { frontmatter: Record<string, unknown> }) {
  const hero = (frontmatter.hero ?? {}) as { name?: string; text?: string; tagline?: string; actions?: Action[] };
  const features = (frontmatter.features ?? []) as Feature[];
  const lines = [`# ${hero.name ?? ''}`, '', hero.text ?? '', '', `> ${hero.tagline ?? ''}`, ''];
  for (const a of hero.actions ?? []) lines.push(`- [${a.text}](${a.link})`);
  lines.push('', '## Features', '');
  for (const f of features) lines.push(`- **${f.title}** (${f.status}): ${f.details}`);
  return <>{lines.join('\n')}</>;
}

export function Home() {
  const { frontmatter } = useFrontmatter();
  if (import.meta.env.SSG_MD) return <HomeMarkdown frontmatter={frontmatter ?? {}} />;

  const hero = (frontmatter?.hero ?? {}) as { text?: string; tagline?: string; actions?: Action[] };
  const features = (frontmatter?.features ?? []) as Feature[];

  return (
    <div className="k-home">
      <section className="k-hero k-wrap">
        <div className="k-hero__copy">
        <h1 className="k-hero__title">{hero.text}</h1>
        <p className="k-hero__tagline">{hero.tagline}</p>
        <div className="k-hero__actions">
          {(hero.actions ?? []).map((a) => (
            <Link key={a.link} href={a.link} className={`k-btn k-btn--${a.theme ?? 'alt'}`}>
              {a.text}
              {a.theme === 'brand' ? <Arrow /> : null}
            </Link>
          ))}
          <span className="k-hero__status">Unreleased: queries run on SQLite and Postgres. The first release is v0.1.0.</span>
        </div>
        </div>
        <QueryTree />
      </section>

      <section className="k-demo k-wrap" aria-labelledby="k-demo-title">
        <h2 id="k-demo-title" className="k-sr">
          A query and the SQL it compiles to
        </h2>
        <div className="k-demo__frame">
          <div className="k-demo__bar">
            <span className="k-tag k-tag--live">Unreleased</span>
            <span className="k-demo__note">This is the compiler's real output. The API is unreleased and can change.</span>
          </div>
          <div className="k-demo__panes">
            <div className="k-pane">
              <div className="k-pane__title">Rust</div>
              <pre className="k-pane__code" tabIndex={0} aria-label="Rust query builder example">
                <RustExample />
              </pre>
            </div>
            <div className="k-demo__seam" aria-hidden="true">
              <Arrow />
            </div>
            <div className="k-pane">
              <div className="k-pane__title">Postgres SQL</div>
              <pre className="k-pane__code k-pane__code--wrap" tabIndex={0} aria-label="Compiled Postgres SQL">
                <SqlExample />
              </pre>
              <div className="k-pane__params">
                <span>parameters</span>
                <code>
                  <P>[</P>
                  <S>"Gryffindor"</S>
                  <P>]</P>
                </code>
              </div>
            </div>
          </div>
        </div>
      </section>

      <section className="k-section k-wrap" aria-labelledby="k-features-title">
        <h2 id="k-features-title" className="k-section__title">
          What kiseri is built around
        </h2>
        <ul className="k-features">
          {features.map((f) => (
            <li key={f.title} className="k-feature">
              <div className="k-feature__head">
                <h3 className="k-feature__title">{f.title}</h3>
                <span className={`k-tag ${f.status === 'Planned' ? 'k-tag--planned' : 'k-tag--live'}`}>{f.status}</span>
              </div>
              <p className="k-feature__text">{f.details}</p>
            </li>
          ))}
        </ul>
      </section>

      <section className="k-section k-wrap" aria-labelledby="k-install-title">
        <h2 id="k-install-title" className="k-section__title">
          Install the CLI
        </h2>
        <p className="k-section__lead">Every channel installs the same <code>kiseri</code> binary. Until v0.1.0 the published one only prints its version, so build the commands from a checkout of the repository.</p>
        <dl className="k-install">
          {installRows.map(([label, cmd]) => (
            <div key={label} className="k-install__row">
              <dt>{label}</dt>
              <dd>
                <code>{cmd}</code>
              </dd>
            </div>
          ))}
        </dl>
      </section>

      <footer className="k-footer k-wrap">
        <p className="k-footer__license">
          Licensed under <a href={`${repo}/blob/main/LICENSE-MIT`}>MIT</a> or{' '}
          <a href={`${repo}/blob/main/LICENSE-APACHE`}>Apache-2.0</a>, at your option.
        </p>
        <nav className="k-footer__links" aria-label="Project">
          <a href={repo}>GitHub</a>
          <a href={`${repo}/releases`}>Releases</a>
          <a href={`${repo}/blob/main/CHANGELOG.md`}>Changelog</a>
          <Link href="/guide/introduction#acknowledgements">Acknowledgements</Link>
        </nav>
      </footer>
    </div>
  );
}

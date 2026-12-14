import { Link } from '@rspress/core/theme-original';
import { type KeyboardEvent, type ReactNode, useEffect, useRef, useState } from 'react';

const repo = 'https://github.com/riipandi/kiseri';
const installCommand = 'cargo add kiseri kiseri-sqlite';

const hero = {
  title: 'A query builder for Rust that reads like SQL',
  tagline:
    'Runtime-agnostic and database-agnostic. Chain methods, see the exact SQL they compile to, and run it on SQLite or Postgres. No ORM, no hidden queries.',
};

const features = [
  {
    title: 'Runtime-agnostic',
    text: 'The core and the SQLite driver need no async runtime. The Postgres driver runs on tokio, smol, or any runtime that implements its Runtime trait.',
    links: [['Drivers', '/guide/drivers#postgres']],
  },
  {
    title: 'Database-agnostic',
    text: 'One query tree, compiled per dialect: the same chain gives $1 for Postgres and ? for SQLite. SQLite and Postgres run today; Turso and libSQL come after.',
    links: [['One query, two dialects', '/guide/query-builder#one-query-two-dialects']],
  },
  {
    title: 'Safe SQL',
    text: 'Values are always bound as parameters and identifiers are always quoted. Raw SQL is available, and its name says so.',
    links: [['Query builder', '/guide/query-builder'], ['Raw SQL', '/guide/query-builder#raw-sql']],
  },
  {
    title: 'Migrations and a CLI',
    text: 'Create and alter tables from Rust, then run migrations from SQL files or Rust code, in batches with checksums. The kiseri command runs them from a terminal, with seeds and one-off queries.',
    links: [['Migrations', '/guide/migrations'], ['The kiseri command', '/guide/cli']],
  },
] as const;

const status = [
  ['Works', 'Query builder, with SQLite and Postgres compilers', '/guide/query-builder'],
  ['Works', 'Drivers: transactions, streams, cancellation, FromRow', '/guide/running-queries'],
  ['Works', 'Schema builders and migrations', '/guide/migrations'],
  ['Works', 'The kiseri command', '/guide/cli'],
  ['Planned', 'Turso and libSQL drivers, a wider query surface, a typed layer', '/guide/roadmap'],
  ['Limits', 'What kiseri does not do yet, and the trade-offs it makes on purpose', '/guide/limitations'],
] as const;

const trySteps = [
  'git clone https://github.com/riipandi/kiseri',
  'cd kiseri',
  'cargo run -p example-sqlite-basic',
] as const;

const compare = [
  ['Hand-written SQL', 'SQL strings on rusqlite or tokio-postgres, with no builder.', '/guide/comparison/raw-sql'],
  ['SQLx', 'You write the SQL and the compiler checks it.', '/guide/comparison/sqlx'],
  ['SeaQuery', 'A released query builder that makes an AST, and the base of SeaORM.', '/guide/comparison/sea-query'],
  ['Diesel', 'The compiler checks queries against your schema.', '/guide/comparison/diesel'],
] as const;

type Dialect = 'postgres' | 'sqlite';

const dialects: Record<Dialect, { label: string; type: string; placeholder: string }> = {
  postgres: { label: 'Postgres', type: 'PostgresDialect', placeholder: '$1' },
  sqlite: { label: 'SQLite', type: 'SqliteDialect', placeholder: '?' },
};

// Token helpers: one class per token kind, colored in home.css.
const K = ({ children }: { children: ReactNode }) => <span className="k-tok-kw">{children}</span>;
const S = ({ children }: { children: ReactNode }) => <span className="k-tok-str">{children}</span>;
const F = ({ children }: { children: ReactNode }) => <span className="k-tok-fn">{children}</span>;
const P = ({ children }: { children: ReactNode }) => <span className="k-tok-punct">{children}</span>;
const V = ({ children }: { children: ReactNode }) => <span className="k-tok-param">{children}</span>;

function RustExample({ dialect }: { dialect: Dialect }) {
  return (
    <code>
      <K>let</K> db <P>=</P> Kiseri<P>::</P>
      <F>new</F>
      <P>(</P>
      {dialects[dialect].type}
      <P>::</P>
      <F>compile_only</F>
      <P>());</P>
      {'\n\n'}
      <K>let</K> query <P>=</P> db{'\n'}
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

function SqlExample({ dialect }: { dialect: Dialect }) {
  return (
    <code>
      <K>select</K> "w"."first_name", "h"."name" <K>as</K> "house" <K>from</K> "wizard" <K>as</K> "w" <K>inner join</K>{' '}
      "house" <K>as</K> "h" <K>on</K> "h"."id" = "w"."house_id" <K>where</K> "h"."name" ={' '}
      <V>{dialects[dialect].placeholder}</V> <K>order by</K> "w"."first_name"
    </code>
  );
}

const iconProps = {
  viewBox: '0 0 16 16',
  width: 16,
  height: 16,
  fill: 'none',
  stroke: 'currentColor',
  strokeWidth: 1.75,
  strokeLinecap: 'round',
  strokeLinejoin: 'round',
  'aria-hidden': true,
} as const;

const Arrow = () => (
  <svg {...iconProps}>
    <path d="M3 8h10M9 4l4 4-4 4" />
  </svg>
);

const CopyIcon = () => (
  <svg {...iconProps}>
    <rect x="5.5" y="5.5" width="8" height="8" rx="1.5" />
    <path d="M10.5 5.5v-1a1.5 1.5 0 0 0-1.5-1.5H4.5A1.5 1.5 0 0 0 3 4.5V9a1.5 1.5 0 0 0 1.5 1.5h1" />
  </svg>
);

const CheckIcon = () => (
  <svg {...iconProps}>
    <path d="m3.5 8.5 3 3 6-7" />
  </svg>
);

const StarIcon = () => (
  <svg viewBox="0 0 16 16" width="16" height="16" fill="currentColor" aria-hidden="true">
    <path d="M8 .8a.9.9 0 0 1 .8.5l1.7 3.6 3.9.5a.9.9 0 0 1 .5 1.5l-2.9 2.7.8 3.9a.9.9 0 0 1-1.3 1L8 12.7l-3.5 1.8a.9.9 0 0 1-1.3-1l.8-3.9L1.1 6.9a.9.9 0 0 1 .5-1.5l3.9-.5L7.2 1.3A.9.9 0 0 1 8 .8Z" />
  </svg>
);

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

// The copy button writes to the clipboard and says so for a moment. Where the clipboard is blocked, it
// selects the text instead, so the reader can press the copy shortcut.
function CopyLine({ text, prompt = true }: { text: string; prompt?: boolean }) {
  const [copied, setCopied] = useState(false);
  const codeRef = useRef<HTMLElement>(null);
  const timer = useRef<number>(0);

  useEffect(() => () => window.clearTimeout(timer.current), []);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setCopied(false), 1800);
    } catch {
      const el = codeRef.current;
      if (!el) return;
      const range = document.createRange();
      range.selectNodeContents(el);
      const selection = window.getSelection();
      selection?.removeAllRanges();
      selection?.addRange(range);
    }
  };

  return (
    <div className="k-copy">
      <code ref={codeRef} className="k-copy__text" data-prompt={prompt ? '$' : undefined}>
        {text}
      </code>
      <button type="button" className="k-copy__btn" onClick={copy} aria-label={`Copy: ${text}`}>
        {copied ? <CheckIcon /> : <CopyIcon />}
        <span className="k-copy__label" aria-live="polite">
          {copied ? 'Copied' : 'Copy'}
        </span>
      </button>
    </div>
  );
}

const starsKey = 'kiseri-stars';

// The count comes from the public GitHub API in the browser, once per session. A failed request, a rate
// limit, or a blocked network leaves the button without a number.
function useStars() {
  const [stars, setStars] = useState<number | null>(null);

  useEffect(() => {
    let live = true;
    try {
      const cached = sessionStorage.getItem(starsKey);
      if (cached !== null) {
        setStars(Number(cached));
        return;
      }
    } catch {
      // Storage can be blocked; fetch without a cache.
    }
    fetch('https://api.github.com/repos/riipandi/kiseri', { headers: { Accept: 'application/vnd.github+json' } })
      .then((r) => (r.ok ? r.json() : Promise.reject(r.status)))
      .then((repoInfo: { stargazers_count?: unknown }) => {
        const n = repoInfo.stargazers_count;
        if (typeof n !== 'number' || !Number.isFinite(n)) return;
        try {
          sessionStorage.setItem(starsKey, String(n));
        } catch {
          // Not cached; the next visit asks again.
        }
        if (live) setStars(n);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, []);

  return stars;
}

function StarButton({ stars }: { stars: number | null }) {
  return (
    <a href={repo} target="_blank" rel="noopener noreferrer" className="k-btn k-btn--alt k-btn--star">
      <StarIcon />
      Star on GitHub
      {stars !== null ? (
        <span className="k-btn__count" aria-label={`${stars} stars`}>
          {new Intl.NumberFormat('en', { notation: 'compact' }).format(stars)}
        </span>
      ) : null}
    </a>
  );
}

function Demo() {
  const [dialect, setDialect] = useState<Dialect>('postgres');
  const tabs = useRef<Record<Dialect, HTMLButtonElement | null>>({ postgres: null, sqlite: null });
  const order: Dialect[] = ['postgres', 'sqlite'];

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== 'ArrowRight' && e.key !== 'ArrowLeft' && e.key !== 'Home' && e.key !== 'End') return;
    e.preventDefault();
    const i = order.indexOf(dialect);
    const next =
      e.key === 'Home' ? order[0] : e.key === 'End' ? order[order.length - 1] : order[(i + (e.key === 'ArrowRight' ? 1 : order.length - 1)) % order.length];
    setDialect(next);
    tabs.current[next]?.focus();
  };

  return (
    <div className="k-demo__frame">
      <div className="k-demo__bar">
        <div className="k-demo__tabs" role="tablist" aria-label="Dialect" onKeyDown={onKeyDown}>
          {order.map((d) => (
            <button
              key={d}
              ref={(el) => {
                tabs.current[d] = el;
              }}
              type="button"
              role="tab"
              id={`k-tab-${d}`}
              aria-selected={dialect === d}
              aria-controls="k-demo-panel"
              tabIndex={dialect === d ? 0 : -1}
              className="k-demo__tab"
              onClick={() => setDialect(d)}
            >
              {dialects[d].label}
            </button>
          ))}
        </div>
        <span className="k-demo__note">The compiler&apos;s real output. Unreleased: names can change before v0.1.0.</span>
      </div>
      <div className="k-demo__panes" role="tabpanel" id="k-demo-panel" aria-labelledby={`k-tab-${dialect}`}>
        <div className="k-pane">
          <div className="k-pane__title">Rust</div>
          <pre className="k-pane__code" tabIndex={0} aria-label="Rust query builder example">
            <RustExample dialect={dialect} />
          </pre>
        </div>
        <div className="k-demo__seam" aria-hidden="true">
          <Arrow />
        </div>
        <div className="k-pane">
          <div className="k-pane__title">{dialects[dialect].label} SQL</div>
          <pre className="k-pane__code k-pane__code--wrap" tabIndex={0} aria-label={`Compiled ${dialects[dialect].label} SQL`}>
            <SqlExample dialect={dialect} />
          </pre>
          <div className="k-pane__params">
            <span>parameters</span>
            <code>
              <P>[</P>
              <F>Text</F>
              <P>(</P>
              <S>"Gryffindor"</S>
              <P>)]</P>
            </code>
          </div>
        </div>
      </div>
    </div>
  );
}

function HomeMarkdown() {
  const lines = [`# Kiseri`, '', `${hero.title}.`, '', `> ${hero.tagline}`, '', '- [Get started](/guide/introduction)', `- [Star on GitHub](${repo})`, ''];
  lines.push('Unreleased: the crates on crates.io (0.0.0) have no API. [Try it from a checkout](/guide/installation#try-the-library) until v0.1.0.', '');
  lines.push('## Built around', '');
  for (const f of features) lines.push(`- **${f.title}**: ${f.text} ${f.links.map(([label, href]) => `[${label}](${href})`).join(', ')}`);
  lines.push('', '## What works today', '');
  for (const [tag, text, href] of status) lines.push(`- ${tag}: [${text}](${href})`);
  lines.push('', '## How it compares', '');
  for (const [name, text, href] of compare) lines.push(`- [${name}](${href}): ${text}`);
  return <>{lines.join('\n')}</>;
}

export function Home() {
  const stars = useStars();
  if (import.meta.env.SSG_MD) return <HomeMarkdown />;

  return (
    <div className="k-home">
      <section className="k-hero k-wrap" aria-labelledby="k-hero-title">
        <div className="k-hero__copy">
          <h1 id="k-hero-title" className="k-hero__title">
            {hero.title}
          </h1>
          <p className="k-hero__tagline">{hero.tagline}</p>
          <div className="k-hero__actions">
            <Link href="/guide/introduction" className="k-btn k-btn--brand">
              Get started
              <Arrow />
            </Link>
            <StarButton stars={stars} />
          </div>
          <div className="k-hero__install">
            <CopyLine text={installCommand} />
            <p className="k-hero__unreleased">
              <span className="k-tag k-tag--live">Unreleased</span> The crates on crates.io (0.0.0) have no API yet, so this works from v0.1.0. Until
              then, <Link href="/guide/installation#try-the-library">try it from a checkout</Link>.
            </p>
          </div>
        </div>
        <QueryTree />
      </section>

      <section className="k-demo k-wrap" aria-labelledby="k-demo-title">
        <h2 id="k-demo-title" className="k-section__title">
          Query in, SQL out
        </h2>
        <p className="k-section__lead">Pick a dialect. The query is the same chain; the compiler changes only what the database needs.</p>
        <Demo />
      </section>

      <section className="k-section k-wrap" aria-labelledby="k-features-title">
        <h2 id="k-features-title" className="k-section__title">
          Built around four ideas
        </h2>
        <ul className="k-features">
          {features.map((f) => (
            <li key={f.title} className="k-feature">
              <h3 className="k-feature__title">{f.title}</h3>
              <p className="k-feature__text">{f.text}</p>
              <p className="k-feature__links">
                {f.links.map(([label, href]) => (
                  <Link key={href} href={href}>
                    {label}
                    <Arrow />
                  </Link>
                ))}
              </p>
            </li>
          ))}
        </ul>
      </section>

      <section className="k-section k-wrap" aria-labelledby="k-try-title">
        <h2 id="k-try-title" className="k-section__title">
          Try it today, from a checkout
        </h2>
        <p className="k-section__lead">Nothing is published yet, but everything marked Works runs in the repository.</p>
        <div className="k-try">
          <ul className="k-status">
            {status.map(([tag, text, href]) => (
              <li key={text}>
                <span className={`k-tag ${tag === 'Works' ? 'k-tag--live' : ''}`}>{tag}</span>
                <Link href={href}>{text}</Link>
              </li>
            ))}
          </ul>
          <div className="k-steps">
            <p className="k-steps__title">Run an example in a minute</p>
            <ol>
              {trySteps.map((step) => (
                <li key={step}>
                  <CopyLine text={step} />
                </li>
              ))}
            </ol>
            <p className="k-steps__note">
              Needs Rust 1.100 and Git 2.29 or later. <Link href="/guide/examples">Thirteen runnable examples</Link>, from a first query to
              migrations.
            </p>
          </div>
        </div>
      </section>

      <section className="k-section k-wrap" aria-labelledby="k-compare-title">
        <h2 id="k-compare-title" className="k-section__title">
          Not sure it fits? See where the others win
        </h2>
        <p className="k-section__lead">Each page compares kiseri on the same points and says when the other tool is the better pick.</p>
        <ul className="k-compare">
          {compare.map(([name, text, href]) => (
            <li key={name}>
              <Link href={href} className="k-compare__item">
                <span className="k-compare__name">
                  {name}
                  <Arrow />
                </span>
                <span className="k-compare__text">{text}</span>
              </Link>
            </li>
          ))}
        </ul>
      </section>

      <section className="k-cta k-wrap" aria-labelledby="k-cta-title">
        <div className="k-cta__panel">
          <div>
            <h2 id="k-cta-title" className="k-cta__title">
              Early, open, and easy to try
            </h2>
            <p className="k-cta__text">Read the introduction, run an example, or star the repository to follow the road to v0.1.0.</p>
          </div>
          <div className="k-hero__actions">
            <Link href="/guide/introduction" className="k-btn k-btn--brand">
              Get started
              <Arrow />
            </Link>
            <StarButton stars={stars} />
            <Link href="/releases" className="k-btn k-btn--ghost">
              Release notes
            </Link>
          </div>
        </div>
      </section>
    </div>
  );
}

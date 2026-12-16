import { Link } from '@rspress/core/theme-original';
import { type KeyboardEvent, type ReactNode, type RefObject, useEffect, useRef, useState } from 'react';

const repo = 'https://github.com/riipandi/kiseri';
const installCommand = 'cargo add kiseri kiseri-sqlite';

const hero = {
  lines: ['Write queries in Rust.', 'See the SQL they run.'],
  tagline: 'A query builder for SQLite and Postgres, with no ORM and no hidden queries.',
};

// Every fact links to the page that backs it.
const trust = [
  ['No unsafe of its own', '/guide/introduction'],
  ['tokio, smol, or your own runtime', '/guide/drivers/official/postgres'],
  ['MIT or Apache-2.0', `${repo}#license`],
  ['Known limitations', '/guide/limitations'],
] as const;

// The number marks a line that a step in the text below the heading explains.
const transactionExample = [
  ['let id = db.transaction().execute(async |trx| {'],
  ['    let wizard = trx.insert_into("wizard")'],
  ['        .values([("first_name", "Harry".into()), ("last_name", "Potter".into())])'],
  ['        .returning("id")', 1],
  ['        .execute_take_first_or_throw().await?;'],
  ['    let id: i64 = wizard.get("id")?;'],
  ['    trx.insert_into("owl")'],
  ['        .values([("name", "Hedwig".into()), ("wizard_id", id.into())])', 2],
  ['        .execute_result().await?;'],
  ['    Ok::<_, Error>(id)', 3],
  ['})'],
  ['.await?;'],
  ['println!("wizard {id} has an owl");'],
] as const;

const steps = [
  ['Insert and get the id back', '`returning` and `execute_take_first_or_throw` hand back the new row.'],
  ['Use it in the next insert', 'The owl row points at the wizard it was just given.'],
  ['Commit on `Ok`, roll back on `Err`', 'The closure result ends the transaction.'],
] as const;


const features = [
  {
    title: 'Runtime-agnostic',
    text: 'The core and the SQLite driver need no async runtime. The Postgres driver runs on tokio, smol, or any runtime that implements its Runtime trait.',
    links: [['Postgres driver', '/guide/drivers/official/postgres']],
  },
  {
    title: 'Database-agnostic',
    text: 'One query tree, compiled per dialect: the same chain gives $1 for Postgres and ? for SQLite. SQLite and Postgres run today; Turso and libSQL come after.',
    links: [['One query, two dialects', '/guide/query-builder#one-query-two-dialects']],
  },
  {
    title: 'Safe SQL',
    text: 'Values are always bound as parameters and identifiers are always quoted. Raw SQL is available, and its name says so.',
    links: [['Query builder', '/guide/query-builder'], ['Raw SQL', '/guide/query-builder/raw-sql']],
  },
  {
    title: 'Migrations and a CLI',
    text: 'Create and alter tables from Rust, then run migrations from SQL files or Rust code, in batches with checksums. The kiseri command runs them from a terminal, with seeds and one-off queries.',
    links: [['Migrations', '/guide/migrations'], ['The kiseri command', '/guide/cli']],
  },
] as const;

const status = [
  ['Works', 'Query builder (joins, CTEs, window functions, upserts, JSON, merge), with SQLite and Postgres compilers', '/guide/query-builder'],
  ['Works', 'Plugins: schema, camelCase, JSON parsing, and duplicate joins, or your own', '/guide/plugins'],
  ['Works', 'Drivers: transactions, streams, cancellation, FromRow', '/guide/running-queries'],
  ['Works', 'Schema builders and migrations', '/guide/migrations'],
  ['Works', 'Typed queries: table handles, insert and update structs, and schema:generate', '/guide/typed-queries'],
  ['Works', 'The kiseri command', '/guide/cli'],
  ['Planned', 'Turso and libSQL drivers', '/guide/roadmap'],
  ['Limits', 'What Kiseri does not do yet, and the trade-offs it makes on purpose', '/guide/limitations'],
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

const dialects: Record<Dialect, { label: string; placeholder: string }> = {
  postgres: { label: 'Postgres', placeholder: '$1' },
  sqlite: { label: 'SQLite', placeholder: '?' },
};

// Token helpers: one class per token kind, colored in home.css.
const K = ({ children }: { children: ReactNode }) => <span className="k-tok-kw">{children}</span>;
const S = ({ children }: { children: ReactNode }) => <span className="k-tok-str">{children}</span>;
const F = ({ children }: { children: ReactNode }) => <span className="k-tok-fn">{children}</span>;
const P = ({ children }: { children: ReactNode }) => <span className="k-tok-punct">{children}</span>;
const V = ({ children }: { children: ReactNode }) => <span className="k-tok-param">{children}</span>;

// Text with `code` spans.
const withCode = (text: string) => text.split('`').map((part, i) => (i % 2 ? <code key={i}>{part}</code> : part));

// A small tokenizer for the Rust snippets: strings, keywords, called names, and punctuation.
const tokenRe = /("[^"]*"|\b(?:let|async|await|Ok)\b|\b[a-z_][a-z0-9_]*(?=\()|[()[\]{}.,;:=|?<>]+)/g;

function highlight(src: string): ReactNode[] {
  return src.split(tokenRe).map((part, i) => {
    if (i % 2 === 0) return part;
    if (part.startsWith('"')) return <S key={i}>{part}</S>;
    if (/^(?:let|async|await|Ok)$/.test(part)) return <K key={i}>{part}</K>;
    if (/^\w+$/.test(part)) return <F key={i}>{part}</F>;
    return <P key={i}>{part}</P>;
  });
}

function RustExample() {
  return (
    <code>
      {highlight(`let query = db
    .select_from("wizard as w")
    .inner_join("house as h", "h.id", "w.house_id")
    .select(["w.first_name", "h.name as house"])
    .and_where("h.name", "=", "Gryffindor")
    .order_by("w.first_name")
    .compile()?;`)}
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

// The copy button writes to the clipboard and says so for a moment. Where the clipboard is blocked, it
// selects the text instead, so the reader can press the copy shortcut.
function CopyLine({ text, prompt = true, quiet = false }: { text: string; prompt?: boolean; quiet?: boolean }) {
  const [copied, setCopied] = useState(false);
  const codeRef = useRef<HTMLElement>(null);
  const timer = useRef<number>(0);

  useEffect(() => () => window.clearTimeout(timer.current), []);

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(text);
      setCopied(true);
      window.clearTimeout(timer.current);
      timer.current = window.setTimeout(() => setCopied(false), 1500);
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
    <div className={quiet ? 'k-copy k-copy--quiet' : 'k-copy'}>
      <code ref={codeRef} className="k-copy__text" data-prompt={prompt ? '$' : undefined}>
        {text}
      </code>
      <button type="button" className="k-copy__btn" onClick={copy} aria-label={`Copy: ${text}`} data-copied={copied}>
        <span className="k-copy__icon">
          <CopyIcon />
          <CheckIcon />
        </span>
        <span className="k-copy__label">{copied ? 'Copied' : 'Copy'}</span>
      </button>
      <span className="k-sr" role="status">
        {copied ? 'Copied to clipboard' : ''}
      </span>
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
  const [ink, setInk] = useState<{ x: number; w: number } | null>(null);

  // The underline is one element that slides to the selected tab. Until it is measured, the tab draws its own.
  useEffect(() => {
    const measure = () => {
      const el = tabs.current[dialect];
      if (el) setInk({ x: el.offsetLeft, w: el.offsetWidth });
    };
    measure();
    document.fonts?.ready.then(measure);
  }, [dialect]);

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
        <div className="k-demo__tabs" role="tablist" aria-label="Dialect" onKeyDown={onKeyDown} data-ink={ink ? '' : undefined}>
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
          <span className="k-demo__ink" aria-hidden="true" style={ink ? { transform: `translateX(${ink.x}px) scaleX(${ink.w})` } : undefined} />
        </div>
      </div>
      <div className="k-demo__panes" role="tabpanel" id="k-demo-panel" aria-labelledby={`k-tab-${dialect}`}>
        <div className="k-pane">
          <div className="k-pane__title">Rust</div>
          <pre className="k-pane__code" tabIndex={0} aria-label="Rust query builder example">
            <RustExample />
          </pre>
        </div>
        <div className="k-pane">
          <div className="k-pane__title">SQL</div>
          <div className="k-sql">
            {order.map((d) => (
              <pre
                key={d}
                className="k-pane__code k-pane__code--wrap k-sql__item"
                data-active={dialect === d}
                tabIndex={dialect === d ? 0 : -1}
                aria-label={`Compiled ${dialects[d].label} SQL`}
              >
                <SqlExample dialect={d} />
              </pre>
            ))}
          </div>
          <div className="k-pane__params">
            <span>Parameters</span>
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

function RunExample() {
  return (
    <div className="k-demo__frame">
      <div className="k-demo__bar">
        <span className="k-demo__note">SQLite, in a transaction</span>
      </div>
      <pre className="k-pane__code k-pane__code--tight" tabIndex={0} aria-label="Rust transaction example">
        <code>
          {transactionExample.map(([line, mark], i) => (
            <span key={i} className="k-line" data-mark={mark}>
              {highlight(line)}
            </span>
          ))}
        </code>
      </pre>
      <div className="k-pane__params">
        <span>Output</span>
        <code>wizard 1 has an owl</code>
      </div>
    </div>
  );
}

function HomeMarkdown() {
  const lines = [`# Kiseri`, '', `${hero.lines.join(' ')}`, '', `> ${hero.tagline}`, '', '- [Get started](/guide/introduction)', `- [Star on GitHub](${repo})`, ''];
  lines.push('Unreleased: the crates on crates.io (0.0.0) have no API. [Try it from a checkout](/guide/installation#try-the-library) until v0.1.0.', '');
  lines.push(trust.map(([text, href]) => `[${text}](${href})`).join(' · '), '');
  lines.push('## Built around', '');
  for (const f of features) lines.push(`- **${f.title}**: ${f.text} ${f.links.map(([label, href]) => `[${label}](${href})`).join(', ')}`);
  lines.push('', '## What works today', '');
  for (const [tag, text, href] of status) lines.push(`- ${tag}: [${text}](${href})`);
  lines.push('', '## How it compares', '');
  for (const [name, text, href] of compare) lines.push(`- [${name}](${href}): ${text}`);
  return <>{lines.join('\n')}</>;
}

// Sections below the hero fade up once as they scroll in. The hidden state is added here, after the page
// is interactive, so the content is visible whenever script or the observer is unavailable.
function useReveal(root: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const host = root.current;
    if (!host || !('IntersectionObserver' in window) || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    const targets = Array.from(host.querySelectorAll<HTMLElement>('.k-run, .k-section, .k-cta'));
    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          entry.target.classList.add('k-in');
          observer.unobserve(entry.target);
        }
      },
      { rootMargin: '0px 0px -8% 0px', threshold: 0.1 },
    );
    for (const el of targets) {
      el.classList.add('k-reveal');
      observer.observe(el);
    }
    return () => {
      observer.disconnect();
      for (const el of targets) el.classList.remove('k-reveal', 'k-in');
    };
  }, [root]);
}

export function Home() {
  const stars = useStars();
  const home = useRef<HTMLDivElement>(null);
  useReveal(home);
  if (import.meta.env.SSG_MD) return <HomeMarkdown />;

  return (
    <div className="k-home" ref={home}>
      <section className="k-hero k-wrap" aria-labelledby="k-hero-title">
        <div className="k-hero__copy">
          <h1 id="k-hero-title" className="k-hero__title">
            {hero.lines.map((line, i) => (
              <span key={line} className={i ? 'k-hero__line k-hero__line--accent' : 'k-hero__line'}>
                {line}{' '}
              </span>
            ))}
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
            <CopyLine text={installCommand} quiet />
            <Link href="/guide/installation#try-the-library" className="k-tag k-tag--live" title="The crates on crates.io (0.0.0) have no API yet. Try it from a checkout.">
              Unreleased
            </Link>
          </div>
          <ul className="k-trust" aria-label="Facts">
            {trust.map(([text, href]) => (
              <li key={text}>{href.startsWith('/') ? <Link href={href}>{text}</Link> : <a href={href}>{text}</a>}</li>
            ))}
          </ul>
        </div>
        <div className="k-hero__demo">
          <Demo />
        </div>
      </section>

      <section className="k-run k-wrap" aria-labelledby="k-run-title">
        <div className="k-run__copy">
          <h2 id="k-run-title" className="k-section__title">
            Run the same chain
          </h2>
          <p className="k-section__lead">Point the same builder at a driver and it runs.</p>
          <ol className="k-notes">
            {steps.map(([title, text]) => (
              <li key={title}>
                <strong>{withCode(title)}</strong>
                <span>{withCode(text)}</span>
              </li>
            ))}
          </ol>
          <p className="k-run__links">
            <Link href="/guide/transactions">Transactions</Link>
            <Link href="/guide/running-queries">Running queries</Link>
          </p>
        </div>
        <RunExample />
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
        <p className="k-section__lead">Each page compares Kiseri on the same points and says when the other tool is the better pick.</p>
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
          <h2 id="k-cta-title" className="k-cta__title">
            Run your first query in a minute
          </h2>
          <p className="k-cta__text">Clone the repository, run an example, and see the SQL for yourself.</p>
          <div className="k-hero__actions">
            <Link href="/guide/introduction" className="k-btn k-btn--brand">
              Get started
              <Arrow />
            </Link>
            <StarButton stars={stars} />
          </div>
          <CopyLine text={trySteps[2]} quiet />
          <p className="k-cta__hint">
            Run it from a checkout, or read the <Link href="/releases">release notes</Link>.
          </p>
        </div>
      </section>
    </div>
  );
}

import { useLang, withBase } from '@rspress/core/runtime';
import { Link } from '@rspress/core/theme-original';
import { type KeyboardEvent, type ReactNode, type RefObject, useEffect, useRef, useState } from 'react';
import { copy as en } from './home-text/en';
import { copy as id } from './home-text/id';
import { useLocalePath } from './localePath';

const repo = 'https://github.com/riipandi/kiseri';
const installCommand = 'cargo add kiseri kiseri-sqlite';

const copies: Record<string, typeof en> = { en, id };

// The landing text of the page's language; English when the language has no copy.
function useCopy(): typeof en {
  return copies[useLang()] ?? en;
}

// Fills `{{name}}` placeholders, the form Rspress's own i18n text uses.
const fill = (text: string, params: Record<string, string | number>) => text.replace(/\{\{(\w+)\}\}/g, (_, key) => String(params[key] ?? ''));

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
  const t = useCopy().copy;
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
      <button type="button" className="k-copy__btn" onClick={copy} aria-label={fill(t.buttonLabel, { text })} data-copied={copied}>
        <span className="k-copy__icon">
          <CopyIcon />
          <CheckIcon />
        </span>
        <span className="k-copy__label">{copied ? t.copied : t.copy}</span>
      </button>
      <span className="k-sr" role="status">
        {copied ? t.copiedStatus : ''}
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
  const t = useCopy().stars;
  const lang = useLang();
  return (
    <a href={repo} target="_blank" rel="noopener noreferrer" className="k-btn k-btn--alt k-btn--star">
      <StarIcon />
      {t.button}
      {stars !== null ? (
        <span className="k-btn__count" aria-label={fill(t.label, { count: stars })}>
          {new Intl.NumberFormat(lang, { notation: 'compact' }).format(stars)}
        </span>
      ) : null}
    </a>
  );
}

function Demo() {
  const t = useCopy().demo;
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
        <div className="k-demo__tabs" role="tablist" aria-label={t.dialectLabel} onKeyDown={onKeyDown} data-ink={ink ? '' : undefined}>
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
          <pre className="k-pane__code" tabIndex={0} aria-label={t.rustLabel}>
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
                aria-label={fill(t.sqlLabel, { dialect: dialects[d].label })}
              >
                <SqlExample dialect={d} />
              </pre>
            ))}
          </div>
          <div className="k-pane__params">
            <span>{t.parameters}</span>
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
  const t = useCopy().run;
  return (
    <div className="k-demo__frame">
      <div className="k-demo__bar">
        <span className="k-demo__note">{t.note}</span>
      </div>
      <pre className="k-pane__code k-pane__code--tight" tabIndex={0} aria-label={t.exampleLabel}>
        <code>
          {transactionExample.map(([line, mark], i) => (
            <span key={i} className="k-line" data-mark={mark}>
              {highlight(line)}
            </span>
          ))}
        </code>
      </pre>
      <div className="k-pane__params">
        <span>{t.output}</span>
        <code>wizard 1 has an owl</code>
      </div>
    </div>
  );
}

function HomeMarkdown() {
  const t = useCopy();
  const path = useLocalePath();
  const link = (text: string, href: string) => `[${text}](${path(href)})`;
  const lines = [`# Kiseri`, '', `${t.hero.lines.join(' ')}`, '', `> ${t.hero.tagline}`, '', `- ${link(t.hero.getStarted, '/guide/introduction')}`, `- [${t.stars.button}](${repo})`, ''];
  lines.push(`${t.markdown.release} ${link(t.markdown.installLink.text, t.markdown.installLink.href)}.`, '');
  lines.push(t.trust.map(({ text, href }) => (href.startsWith('/') ? link(text, href) : `[${text}](${href})`)).join(' · '), '');
  lines.push(`## ${t.markdown.builtAround}`, '');
  for (const f of t.features.items) lines.push(`- **${f.title}**: ${f.text} ${f.links.map(({ text, href }) => link(text, href)).join(', ')}`);
  lines.push('', `## ${t.markdown.worksToday}`, '');
  for (const { tag, text, href } of t.try.status) lines.push(`- ${tag}: ${link(text, href)}`);
  lines.push('', `## ${t.markdown.howCompares}`, '');
  for (const { name, text, href } of t.compare.items) lines.push(`- ${link(name, href)}: ${text}`);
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
  const t = useCopy();
  const path = useLocalePath();
  const stars = useStars();
  const home = useRef<HTMLDivElement>(null);
  useReveal(home);
  if (import.meta.env.SSG_MD) return <HomeMarkdown />;

  return (
    <div className="k-home" ref={home}>
      <section className="k-hero k-wrap" aria-labelledby="k-hero-title">
        <div className="k-hero__copy">
          <h1 id="k-hero-title" className="k-hero__title">
            {t.hero.lines.map((line, i) => (
              <span key={line} className={i ? 'k-hero__line k-hero__line--accent' : 'k-hero__line'}>
                {line}{' '}
              </span>
            ))}
          </h1>
          <p className="k-hero__tagline">{t.hero.tagline}</p>
          <div className="k-hero__actions">
            <Link href={path('/guide/introduction')} className="k-btn k-btn--brand">
              {t.hero.getStarted}
              <Arrow />
            </Link>
            <StarButton stars={stars} />
          </div>
          <div className="k-hero__install">
            <CopyLine text={installCommand} quiet />
            <Link href={path('/guide/installation#add-the-library')} className="k-tag k-tag--live" title={t.hero.releaseTitle}>
              {t.hero.release}
            </Link>
          </div>
          <ul className="k-trust" aria-label={t.hero.factsLabel}>
            {t.trust.map(({ text, href }) => (
              <li key={text}>{href.startsWith('/') ? <Link href={path(href)}>{text}</Link> : <a href={href}>{text}</a>}</li>
            ))}
          </ul>
        </div>
        <div className="k-hero__demo">
          <Demo />
        </div>
      </section>

      <section className="k-section k-wrap" aria-labelledby="k-video-title">
        <h2 id="k-video-title" className="k-section__title">
          {t.video.title}
        </h2>
        <p className="k-section__lead">{t.video.lead}</p>
        <video
          className="k-video"
          controls
          playsInline
          preload="none"
          width={1920}
          height={1080}
          poster={withBase('/kiseri-explainer.webp')}
          src={withBase('/kiseri-explainer.mp4')}
          aria-label={t.video.label}
        />
      </section>

      <section className="k-run k-wrap" aria-labelledby="k-run-title">
        <div className="k-run__copy">
          <h2 id="k-run-title" className="k-section__title">
            {t.run.title}
          </h2>
          <p className="k-section__lead">{t.run.lead}</p>
          <ol className="k-notes">
            {t.run.steps.map(({ title, text }) => (
              <li key={title}>
                <strong>{withCode(title)}</strong>
                <span>{withCode(text)}</span>
              </li>
            ))}
          </ol>
          <p className="k-run__links">
            {t.run.links.map(({ text, href }) => (
              <Link key={href} href={path(href)}>
                {text}
              </Link>
            ))}
          </p>
        </div>
        <RunExample />
      </section>

      <section className="k-section k-band k-band--a k-wrap" aria-labelledby="k-features-title">
        <h2 id="k-features-title" className="k-section__title">
          {t.features.title}
        </h2>
        <ul className="k-features">
          {t.features.items.map((f) => (
            <li key={f.title} className="k-feature">
              <h3 className="k-feature__title">{f.title}</h3>
              <p className="k-feature__text">{f.text}</p>
              <p className="k-feature__links">
                {f.links.map(({ text, href }) => (
                  <Link key={href} href={path(href)}>
                    {text}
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
          {t.try.title}
        </h2>
        <p className="k-section__lead">{t.try.lead}</p>
        <div className="k-try">
          <ul className="k-status">
            {t.try.status.map(({ tag, live, text, href }) => (
              <li key={text}>
                <span className={`k-tag ${live ? 'k-tag--live' : ''}`}>{tag}</span>
                <Link href={path(href)}>{text}</Link>
              </li>
            ))}
          </ul>
          <div className="k-steps">
            <p className="k-steps__title">{t.try.stepsTitle}</p>
            <ol>
              {t.try.steps.map((step) => (
                <li key={step}>
                  <CopyLine text={step} />
                </li>
              ))}
            </ol>
            <p className="k-steps__note">
              {t.try.noteBefore}
              <Link href={path(t.try.noteLink.href)}>{t.try.noteLink.text}</Link>
              {t.try.noteAfter}
            </p>
          </div>
        </div>
      </section>

      <section className="k-section k-band k-band--b k-wrap" aria-labelledby="k-compare-title">
        <h2 id="k-compare-title" className="k-section__title">
          {t.compare.title}
        </h2>
        <p className="k-section__lead">{t.compare.lead}</p>
        <ul className="k-compare">
          {t.compare.items.map(({ name, text, href }) => (
            <li key={name}>
              <Link href={path(href)} className="k-compare__item">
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
            {t.cta.title}
          </h2>
          <p className="k-cta__text">{t.cta.text}</p>
          <div className="k-hero__actions">
            <Link href={path('/guide/introduction')} className="k-btn k-btn--brand">
              {t.hero.getStarted}
              <Arrow />
            </Link>
            <StarButton stars={stars} />
          </div>
          <CopyLine text={t.try.steps[2]} quiet />
          <p className="k-cta__hint">
            {t.cta.hintBefore}
            <Link href={path(t.cta.hintLink.href)}>{t.cta.hintLink.text}</Link>
            {t.cta.hintAfter}
          </p>
        </div>
      </section>
    </div>
  );
}

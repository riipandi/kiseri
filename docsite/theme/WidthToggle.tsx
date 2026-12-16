import { useI18n, usePage } from '@rspress/core/runtime';
import { useEffect, useState } from 'react';

const KEY = 'kiseri-layout';

// Compact is the default. The head script in rspress.config.ts has already set `data-layout` by the time
// this mounts, so the first render only follows it; the icon swap is CSS, which keeps the markup the same
// on the server and the client.
export function WidthToggle() {
  const t = useI18n();
  const { page } = usePage();
  const [wide, setWide] = useState(false);

  useEffect(() => {
    // The head script normally set the attribute already; this is the fallback when it did not run.
    const root = document.documentElement;
    if (root.dataset.layout !== 'wide' && root.dataset.layout !== 'compact') {
      let stored: string | null = null;
      try {
        stored = localStorage.getItem(KEY);
      } catch {
        // Storage can be blocked; fall back to compact.
      }
      root.dataset.layout = stored === 'wide' ? 'wide' : 'compact';
    }
    setWide(root.dataset.layout === 'wide');
  }, []);

  const toggle = () => {
    const next = wide ? 'compact' : 'wide';
    document.documentElement.dataset.layout = next;
    try {
      localStorage.setItem(KEY, next);
    } catch {
      // Storage can be blocked; the choice then lasts until the page unloads.
    }
    setWide(!wide);
  };

  // Docs and the release notes use the container width; the home page and the 404 page do not.
  if (page.pageType !== 'doc') return null;

  return (
    <button type="button" className="k-width-toggle" aria-pressed={wide} aria-label={t('widthToggle')} title={t('widthToggle')} onClick={toggle}>
      <svg className="k-width-toggle__expand" viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d="M3 5v14M21 5v14M12 12H7.5M10 9.5 7.5 12l2.5 2.5M12 12h4.5M14 9.5l2.5 2.5-2.5 2.5" />
      </svg>
      <svg className="k-width-toggle__contract" viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d="M3 5v14M21 5v14M7 12h4M9 9.5l2.5 2.5L9 14.5M17 12h-4M15 9.5 12.5 12l2.5 2.5" />
      </svg>
    </button>
  );
}

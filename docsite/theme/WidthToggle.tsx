import { useI18n } from '@rspress/core/runtime';
import { useEffect, useState } from 'react';

const KEY = 'kiseri-layout';

// Compact is the default. The head script in rspress.config.ts has already set `data-layout` by the time
// this mounts, so the first render only follows it; the icon swap is CSS, which keeps the markup the same
// on the server and the client.
export function WidthToggle() {
  const t = useI18n();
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

  return (
    <button type="button" className="k-width-toggle" aria-pressed={wide} aria-label={t('widthToggle')} title={t('widthToggle')} onClick={toggle}>
      <svg className="k-width-toggle__expand" viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d="M10 12H3M6 8l-3 4 3 4M14 12h7M18 8l3 4-3 4" />
      </svg>
      <svg className="k-width-toggle__contract" viewBox="0 0 24 24" width="20" height="20" fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
        <path d="M3 12h8M8 8l3 4-3 4M21 12h-8M16 8l-3 4 3 4" />
      </svg>
    </button>
  );
}

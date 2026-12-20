import '../assets/index.css';
import '../assets/layout.css';
import '../assets/home.css';
import '../assets/releases.css';
import '../assets/flow.css';
import '../assets/motion.css';
import { useHead, useLocation } from '@rspress/core/runtime';
import { useEffect } from 'react';
import { Layout as BaseLayout } from '@rspress/core/theme-original';
import { useLayoutSync } from './DisplaySettings';
import { Home } from './Home';
import { SiteFooter } from './SiteFooter';
import { useHasSidebar } from './siteNav';
import { ForeignLanguage, UntranslatedNotice } from './UntranslatedNotice';

export * from '@rspress/core/theme-original';
// Rspress's own `Layout` imports `Nav` from the theme, so this replaces theirs.
export { Nav } from './Nav';

// On a page load or a navigation the active sidebar row is brought into view inside the sidebar. Only the sidebar's own
// scroll moves (`scrollIntoView` could move the page too), and a row already in view stays put.
function useActiveRowInView() {
  const { pathname } = useLocation();
  useEffect(() => {
    let inner = 0;
    const outer = requestAnimationFrame(() => {
      inner = requestAnimationFrame(() => {
        const box = document.querySelector<HTMLElement>('.rp-doc-layout__sidebar');
        const row = box?.querySelector<HTMLElement>('.rp-sidebar-item--active');
        if (!box || !row) return;
        const room = 16;
        const view = box.getBoundingClientRect();
        const rect = row.getBoundingClientRect();
        // The sidebar's lower part can sit under the footer; only the part inside the window counts.
        const above = rect.top - view.top - room;
        const below = rect.bottom - Math.min(view.bottom, window.innerHeight) + room;
        if (above < 0) box.scrollTop += above;
        else if (below > 0) box.scrollTop += below;
      });
    });
    return () => {
      cancelAnimationFrame(outer);
      cancelAnimationFrame(inner);
    };
  }, [pathname]);
}

// A link to `#id` of an accordion (`<details id>`) opens it: browsers open a closed `<details>` only for a target
// inside it, not for the element itself. This runs on load and on every hash change, before the motion class is on,
// so a deep link opens at once instead of animating from a closed state.
function useOpenAccordionFromHash() {
  const { pathname } = useLocation();
  useEffect(() => {
    const open = () => {
      const target = document.getElementById(decodeURIComponent(window.location.hash.slice(1)));
      if (target instanceof HTMLDetailsElement) target.open = true;
    };
    open();
    window.addEventListener('hashchange', open, { passive: true });
    return () => window.removeEventListener('hashchange', open);
  }, [pathname]);
}

// motion.css only runs under `html.k-motion`. Adding it two frames after mount keeps whatever state the page
// loads in (a stored wide layout, the active sidebar row, a theme) from animating in.
export function Layout() {
  const hasSidebar = useHasSidebar();
  // layout.css applies the wide layout to pages with the docs sidebar only; the attribute is in the built HTML, so
  // a stored wide layout does not flash on the pages it does not apply to.
  useHead({ htmlAttrs: hasSidebar ? { 'data-sidebar': 'true' } : {} });
  useLayoutSync();
  useActiveRowInView();
  useOpenAccordionFromHash();

  useEffect(() => {
    let inner = 0;
    const outer = requestAnimationFrame(() => {
      inner = requestAnimationFrame(() => document.documentElement.classList.add('k-motion'));
    });
    return () => {
      cancelAnimationFrame(outer);
      cancelAnimationFrame(inner);
    };
  }, []);

  return <BaseLayout HomeLayout={Home} beforeDocContent={<UntranslatedNotice />} components={{ wrapper: ForeignLanguage }} bottom={<SiteFooter />} />;
}

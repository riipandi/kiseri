import '../assets/index.css';
import '../assets/layout.css';
import '../assets/home.css';
import '../assets/releases.css';
import '../assets/flow.css';
import '../assets/motion.css';
import { useHead } from '@rspress/core/runtime';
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

// motion.css only runs under `html.k-motion`. Adding it two frames after mount keeps whatever state the page
// loads in (a stored wide layout, the active sidebar row, a theme) from animating in.
export function Layout() {
  const hasSidebar = useHasSidebar();
  // layout.css applies the wide layout to pages with the docs sidebar only; the attribute is in the built HTML, so
  // a stored wide layout does not flash on the pages it does not apply to.
  useHead({ htmlAttrs: hasSidebar ? { 'data-sidebar': 'true' } : {} });
  useLayoutSync();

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

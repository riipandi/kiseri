import './index.css';
import './layout.css';
import './home.css';
import './releases.css';
import { Layout as BaseLayout } from '@rspress/core/theme-original';
import { Home } from './Home';
import { SiteFooter } from './SiteFooter';
import { VersionSwitcher } from './VersionSwitcher';
import { WidthToggle } from './WidthToggle';

export * from '@rspress/core/theme-original';

export function Layout() {
  return <BaseLayout HomeLayout={Home} afterNavTitle={<VersionSwitcher />} afterNavMenu={<WidthToggle />} bottom={<SiteFooter />} />;
}

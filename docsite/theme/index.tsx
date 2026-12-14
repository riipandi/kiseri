import './index.css';
import './home.css';
import './releases.css';
import { Layout as BaseLayout } from '@rspress/core/theme-original';
import { Home } from './Home';
import { VersionSwitcher } from './VersionSwitcher';

export * from '@rspress/core/theme-original';

export function Layout() {
  return <BaseLayout HomeLayout={Home} afterNavTitle={<VersionSwitcher />} />;
}

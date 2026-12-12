import './index.css';
import './home.css';
import { Layout as BaseLayout } from '@rspress/core/theme-original';
import { Home } from './Home';

export * from '@rspress/core/theme-original';

export function Layout() {
  return <BaseLayout HomeLayout={Home} />;
}

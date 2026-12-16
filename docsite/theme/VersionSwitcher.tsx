import { useI18n, useSite, useVersion } from '@rspress/core/runtime';
import { Dropdown } from './Dropdown';
import { useSwitchRoute } from './switchRoute';

// The documentation version in the header. With one version the list holds only the current one, so the
// header still shows which docs the reader is on; with more, each other version links to this page.
export function VersionSwitcher() {
  const t = useI18n();
  const { site } = useSite();
  const current = useVersion();
  const switchRoute = useSwitchRoute();
  const versions: string[] = site.multiVersion?.versions ?? [];

  if (versions.length === 0) return null;

  const items = versions.map((v) => ({ key: v, text: v, href: v === current ? undefined : switchRoute({ version: v }) }));
  return <Dropdown className="k-version" label={`${t('navVersion')} (${current})`} trigger={current} items={items} />;
}

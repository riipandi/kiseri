import { useSite, useVersion } from '@rspress/core/runtime';
import { IconArrowDown, SvgWrapper, useHoverGroup } from '@rspress/core/theme-original';

// Rspress draws its own switcher only from two versions up. With one version this draws the same
// dropdown, so the header shows which docs the reader is on; from the second version on it steps aside.
export function VersionSwitcher() {
  const { site } = useSite();
  const current = useVersion();
  const versions: string[] = site.multiVersion?.versions ?? [];
  const { hoverGroup, handleMouseEnter, handleMouseLeave } = useHoverGroup({
    items: versions.map((text) => ({ text })),
    activeMatcher: (item) => item.text === current,
  });

  if (versions.length !== 1) return null;

  return (
    <ul className="rp-nav-menu kiseri-version-switcher">
      <li className="rp-nav-menu__item" onMouseEnter={handleMouseEnter} onMouseLeave={handleMouseLeave}>
        <div className="rp-nav-menu__item__container">
          {current}
          <SvgWrapper icon={IconArrowDown} className="rp-nav-menu__item__icon" />
        </div>
        {hoverGroup}
      </li>
    </ul>
  );
}

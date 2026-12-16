import { ThemeContext, useI18n, useSite } from '@rspress/core/runtime';
import { IconMoon, IconSun, SvgWrapper } from '@rspress/core/theme-original';
import { useContext } from 'react';
import { flushSync } from 'react-dom';
// The icon swap and the View Transition rules live in Rspress's own stylesheets for the switch it no longer renders.
import '@rspress/core/dist/theme/components/SwitchAppearance/index.css';
import '@rspress/core/dist/theme/components/SwitchAppearance/global.css';

let transitioning = false;

// Rspress's theme switch is a `div` with a click handler: a keyboard cannot reach it and a screen reader
// finds no name. This is the same switch as a button, with its label in the page's language. The View
// Transition is Rspress's own (`themeConfig.enableAppearanceAnimation`, drawn by motion.css as a cross-fade),
// minus the circle origin, which motion.css does not use.
export function SwitchAppearance({ onClick }: { onClick?: () => void }) {
  const t = useI18n();
  const { theme, setTheme = () => {} } = useContext(ThemeContext);
  const { site } = useSite();

  const toggle = () => {
    if (transitioning) return;
    const next = theme === 'dark' ? 'light' : 'dark';
    const apply = () => {
      setTheme(next);
      onClick?.();
    };
    const animate =
      site?.themeConfig?.enableAppearanceAnimation && typeof document.startViewTransition === 'function' && !window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    if (!animate) return apply();

    const root = document.documentElement;
    transitioning = true;
    root.classList.add('rp-appearance-transition');
    const done = () => {
      root.classList.remove('rp-appearance-transition');
      transitioning = false;
    };
    try {
      const transition = document.startViewTransition(() => flushSync(apply));
      transition.finished.then(done, done);
    } catch {
      done();
      apply();
    }
  };

  return (
    <button type="button" className="rp-switch-appearance" aria-label={t('themeToggle')} title={t('themeToggle')} onClick={toggle}>
      <SvgWrapper className="rp-switch-appearance__icon rp-switch-appearance__icon--sun" icon={IconSun} fill="currentColor" />
      <SvgWrapper className="rp-switch-appearance__icon rp-switch-appearance__icon--moon" icon={IconMoon} fill="currentColor" />
    </button>
  );
}

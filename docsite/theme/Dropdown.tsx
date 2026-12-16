import { IconArrowDown, Link, SvgWrapper } from '@rspress/core/theme-original';
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';

export interface DropdownItem {
  key: string;
  text: string;
  // The current entry has no link: it is where the reader already is.
  href?: string;
  lang?: string;
}

interface DropdownProps {
  label: string;
  trigger: ReactNode;
  className?: string;
  // A short list of links (the language and version switchers) ...
  items?: DropdownItem[];
  // ... or a menu of `menuitemradio` buttons, which the arrow keys walk (the display settings).
  menu?: ReactNode;
}

// A button that opens a short list, for the header's switchers and display settings. Rspress's own
// dropdowns open on hover only, which a keyboard cannot do. This one opens on click, Enter, or Space (and
// ArrowDown for a menu), closes on Escape (focus returns to the button), on a click outside, and when focus
// leaves it. A list of links is plain links in tab order; a menu moves focus onto its checked item and walks
// its items with the arrow keys, Home, and End.
export function Dropdown({ label, trigger, items, menu, className }: DropdownProps) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const listId = useId();

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKeyDown = (event: globalThis.KeyboardEvent) => {
      if (event.key !== 'Escape') return;
      setOpen(false);
      button.current?.focus();
    };
    document.addEventListener('pointerdown', onPointerDown);
    document.addEventListener('keydown', onKeyDown);
    return () => {
      document.removeEventListener('pointerdown', onPointerDown);
      document.removeEventListener('keydown', onKeyDown);
    };
  }, [open]);

  const menuItems = () => Array.from(root.current?.querySelectorAll<HTMLElement>('[role="menuitemradio"]') ?? []);

  useEffect(() => {
    if (!open || !menu) return;
    const all = menuItems();
    (all.find((el) => el.getAttribute('aria-checked') === 'true') ?? all[0])?.focus();
  }, [open, menu]);

  const onKeyDown = (event: KeyboardEvent) => {
    if (!menu) return;
    if (!open) {
      if (event.target === button.current && event.key === 'ArrowDown') {
        event.preventDefault();
        setOpen(true);
      }
      return;
    }
    const all = menuItems();
    const at = all.indexOf(document.activeElement as HTMLElement);
    const next = { ArrowDown: (at + 1) % all.length, ArrowUp: (at - 1 + all.length) % all.length, Home: 0, End: all.length - 1 }[event.key];
    if (next === undefined || all.length === 0) return;
    event.preventDefault();
    all[next].focus();
  };

  return (
    <div
      ref={root}
      className={`k-dropdown ${className ?? ''}`}
      onKeyDown={onKeyDown}
      onBlur={(event) => {
        if (!root.current?.contains(event.relatedTarget as Node | null)) setOpen(false);
      }}
    >
      <button
        ref={button}
        type="button"
        className="k-dropdown__button"
        aria-label={label}
        aria-haspopup={menu ? 'menu' : undefined}
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        onClick={() => setOpen(!open)}
      >
        {trigger}
        <SvgWrapper icon={IconArrowDown} className="k-dropdown__chevron" />
      </button>
      {open && menu ? (
        <div id={listId} role="menu" aria-label={label} className="k-dropdown__list k-dropdown__menu">
          {menu}
        </div>
      ) : null}
      {open && items ? (
        <ul id={listId} className="k-dropdown__list">
          {items.map((item) => (
            <li key={item.key}>
              {item.href ? (
                <Link href={item.href} className="k-dropdown__item" lang={item.lang} hrefLang={item.lang} onClick={() => setOpen(false)}>
                  {item.text}
                </Link>
              ) : (
                <span className="k-dropdown__item k-dropdown__item--current" aria-current="true">
                  {item.text}
                </span>
              )}
            </li>
          ))}
        </ul>
      ) : null}
    </div>
  );
}

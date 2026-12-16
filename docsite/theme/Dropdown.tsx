import { IconArrowDown, Link, SvgWrapper } from '@rspress/core/theme-original';
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';

export interface DropdownItem {
  key: string;
  text: string;
  // The current entry has no link: it is where the reader already is.
  href?: string;
  lang?: string;
}

// A button that opens a short list of links, for the header's language and version switchers. Rspress's own
// dropdowns open on hover only, which a keyboard cannot do. This one opens on click, Enter, or Space, closes
// on Escape (focus returns to the button), on a click outside, and when focus leaves it, and the list is
// plain links in tab order.
export function Dropdown({ label, trigger, items, className }: { label: string; trigger: ReactNode; items: DropdownItem[]; className?: string }) {
  const [open, setOpen] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const button = useRef<HTMLButtonElement>(null);
  const listId = useId();

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (event: PointerEvent) => {
      if (!root.current?.contains(event.target as Node)) setOpen(false);
    };
    const onKeyDown = (event: KeyboardEvent) => {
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

  return (
    <div
      ref={root}
      className={`k-dropdown ${className ?? ''}`}
      onBlur={(event) => {
        if (!root.current?.contains(event.relatedTarget as Node | null)) setOpen(false);
      }}
    >
      <button ref={button} type="button" className="k-dropdown__button" aria-label={label} aria-expanded={open} aria-controls={open ? listId : undefined} onClick={() => setOpen(!open)}>
        {trigger}
        <SvgWrapper icon={IconArrowDown} className="k-dropdown__chevron" />
      </button>
      {open ? (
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

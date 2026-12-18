import { clsx } from 'clsx';
import { Check, type LucideIcon } from 'lucide-react';
import { useEffect, useRef, type ReactNode } from 'react';

interface MenuProps {
  label: string;
  /** The menu opens next to this element, which gets the focus back, or at this place. */
  anchor: HTMLElement | DOMRect | null;
  onClose: () => void;
  /** At least as wide as the anchor, for the choices of a field. */
  matchWidth?: boolean;
  children: ReactNode;
}

const items = (menu: HTMLElement) => [
  ...menu.querySelectorAll<HTMLElement>('[role^="menuitem"]:not(:disabled)'),
];

/** A popup menu. Render it only while open. Arrow keys, Home, End and typing move through it. */
export function Menu({ label, anchor, onClose, matchWidth, children }: MenuProps) {
  const menu = useRef<HTMLDivElement>(null);
  const close = useRef(onClose);
  useEffect(() => {
    close.current = onClose;
  }, [onClose]);

  useEffect(() => {
    const element = menu.current;
    if (!element) return;
    const button = anchor instanceof HTMLElement ? anchor : null;
    const before = document.activeElement;
    const place = anchor instanceof HTMLElement ? anchor.getBoundingClientRect() : anchor;
    const box = place ?? new DOMRect(innerWidth / 2 - 120, 120, 0, 0);
    if (matchWidth) element.style.minWidth = `${Math.min(320, Math.max(200, box.width))}px`;
    element.showPopover();
    // Unlike the bounding box, these are not affected by the opening animation.
    const { offsetWidth: width, offsetHeight: height } = element;
    const below = box.bottom + 4 + height <= innerHeight - 8;
    const top = below ? box.bottom + 4 : Math.max(8, box.top - height - 4);
    const left = Math.max(8, Math.min(box.left, innerWidth - width - 8));
    element.style.top = `${top}px`;
    element.style.left = `${left}px`;
    element.style.transformOrigin = `${box.left + box.width / 2 - left}px ${below ? '0' : '100%'}`;
    // A field that narrows the list comes first, but not the form for another time.
    const field = [...element.querySelectorAll('input')].find((input) => input.form === null);
    const chosen = element.querySelector<HTMLElement>('[aria-checked="true"]');
    (field ?? chosen ?? items(element)[0])?.focus();
    chosen?.scrollIntoView({ block: 'nearest' });
    const outside = (event: PointerEvent) => {
      const target = event.target as Node;
      if (!element.contains(target) && !button?.contains(target)) close.current();
    };
    // Clicking into the message frame sends no pointer event to this page, but takes its focus.
    const away = () => close.current();
    document.addEventListener('pointerdown', outside, true);
    window.addEventListener('blur', away);
    return () => {
      window.removeEventListener('blur', away);
      document.removeEventListener('pointerdown', outside, true);
      const hadFocus = element.contains(document.activeElement);
      if (element.matches(':popover-open')) element.hidePopover();
      const back = button ?? before;
      if (hadFocus && back instanceof HTMLElement) back.focus();
    };
  }, [anchor, matchWidth]);

  return (
    <div
      ref={menu}
      popover="manual"
      role="menu"
      aria-label={label}
      onKeyDown={(event) => {
        const inForm = document.activeElement?.closest('form');
        if (inForm && event.key !== 'Escape') return;
        if (event.key === 'Escape' || event.key === 'Tab') {
          event.preventDefault();
          event.stopPropagation();
          onClose();
          return;
        }
        const all = items(event.currentTarget);
        const index = all.indexOf(document.activeElement as HTMLElement);
        const typing = document.activeElement instanceof HTMLInputElement;
        let next: HTMLElement | undefined;
        if (event.key === 'ArrowDown') next = all[(index + 1) % all.length];
        else if (event.key === 'ArrowUp') next = all.at(index <= 0 ? -1 : index - 1);
        else if (!typing && event.key === 'Home') next = all[0];
        else if (!typing && event.key === 'End') next = all.at(-1);
        else if (!typing && /^\S$/.test(event.key) && !event.ctrlKey && !event.metaKey) {
          const rest = [...all.slice(index + 1), ...all.slice(0, index + 1)];
          const start = event.key.toLowerCase();
          next = rest.find((item) => item.textContent.trim().toLowerCase().startsWith(start));
        } else return;
        event.preventDefault();
        event.stopPropagation();
        next?.focus();
      }}
      className="menu-open fixed inset-auto m-0 max-h-[min(420px,70vh)] max-w-[320px] min-w-[200px] overflow-y-auto glass rounded-box bg-raised p-1.5 text-ink shadow-float"
    >
      {children}
    </div>
  );
}

interface MenuItemProps {
  icon?: LucideIcon;
  children: ReactNode;
  detail?: string | undefined;
  checked?: boolean;
  danger?: boolean;
  disabled?: boolean;
  onSelect: () => void;
}

export function MenuItem({
  icon: Icon,
  children,
  detail,
  checked,
  danger,
  disabled,
  onSelect,
}: MenuItemProps) {
  return (
    <button
      type="button"
      role={checked === undefined ? 'menuitem' : 'menuitemcheckbox'}
      aria-checked={checked}
      tabIndex={-1}
      disabled={disabled}
      onClick={onSelect}
      className={clsx(
        'flex min-h-8 w-full items-center gap-2.5 rounded-[10px] px-2.5 py-1 text-left hover:bg-hover focus:bg-hover focus:outline-none disabled:opacity-45',
        danger && 'text-danger',
      )}
    >
      {Icon && <Icon size={16} strokeWidth={1.75} className="shrink-0" aria-hidden />}
      {checked !== undefined && (
        <Check size={15} className={clsx('shrink-0', !checked && 'invisible')} aria-hidden />
      )}
      <span className="min-w-0 truncate">{children}</span>
      {detail && <span className="ml-auto pl-4 text-small text-ink-faint">{detail}</span>}
    </button>
  );
}

export const MenuLine = () => <hr className="mx-1 my-1.5 border-line" />;

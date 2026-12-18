import { useId, useRef, type ReactNode } from 'react';
import { Kbd } from './Kbd';

interface TooltipProps {
  label: string;
  shortcut?: string | undefined;
  side?: 'bottom' | 'right';
  children: ReactNode;
}

/**
 * Visual label for an icon-only control, which must carry its own `aria-label`. Uses the top layer
 * so scrolling panels cannot clip it.
 */
export function Tooltip({ label, shortcut, side = 'bottom', children }: TooltipProps) {
  const id = useId();
  const tip = useRef<HTMLSpanElement>(null);
  const timer = useRef<number>(undefined);

  const show = (anchor: HTMLElement) => {
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => {
      const element = tip.current;
      if (!element?.isConnected || !anchor.isConnected) return;
      element.showPopover();
      const a = anchor.getBoundingClientRect();
      const t = element.getBoundingClientRect();
      const left = side === 'right' ? a.right + 8 : a.left + a.width / 2 - t.width / 2;
      const top = side === 'right' ? a.top + a.height / 2 - t.height / 2 : a.bottom + 6;
      element.style.left = `${Math.max(6, Math.min(left, window.innerWidth - t.width - 6))}px`;
      element.style.top = `${Math.min(top, window.innerHeight - t.height - 6)}px`;
    }, 450);
  };
  const hide = () => {
    window.clearTimeout(timer.current);
    if (tip.current?.matches(':popover-open')) tip.current.hidePopover();
  };

  return (
    <span
      className="inline-flex"
      onPointerEnter={(event) => show(event.currentTarget)}
      onPointerLeave={hide}
      onPointerDown={hide}
      onFocus={(event) => {
        if (event.target.matches(':focus-visible')) show(event.currentTarget);
      }}
      onBlur={hide}
    >
      {children}
      <span
        ref={tip}
        id={id}
        popover="manual"
        aria-hidden
        className="tip-in pointer-events-none fixed inset-auto hidden m-0 items-center gap-2 glass-ink rounded-control bg-ink px-2 py-1 text-small text-sheet open:flex"
      >
        {label}
        {shortcut && <Kbd inverted>{shortcut}</Kbd>}
      </span>
    </span>
  );
}

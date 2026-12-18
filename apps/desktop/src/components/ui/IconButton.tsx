import { clsx } from 'clsx';
import type { LucideIcon } from 'lucide-react';
import { useState, type ComponentProps } from 'react';
import { Tooltip } from './Tooltip';

interface IconButtonProps extends Omit<ComponentProps<'button'>, 'children'> {
  icon: LucideIcon;
  label: string;
  shortcut?: string | undefined;
  tooltipSide?: 'bottom' | 'right';
  /** For something that is on or off. Turning it on fills the icon like a glass. */
  filled?: boolean;
}

export function IconButton({
  icon: Icon,
  label,
  shortcut,
  tooltipSide,
  filled,
  className,
  ...props
}: IconButtonProps) {
  return (
    <Tooltip label={label} shortcut={shortcut} {...(tooltipSide && { side: tooltipSide })}>
      <button
        type="button"
        aria-label={label}
        className={clsx(
          'press grid size-8 place-items-center rounded-control text-ink-soft transition duration-150 hover:bg-hover hover:text-ink',
          'disabled:pointer-events-none disabled:opacity-40',
          className,
        )}
        {...props}
      >
        {filled === undefined ? (
          <Icon size={17} strokeWidth={1.75} aria-hidden />
        ) : (
          <Filling icon={Icon} filled={filled} />
        )}
      </button>
    </Tooltip>
  );
}

function Filling({ icon: Icon, filled }: { icon: LucideIcon; filled: boolean }) {
  const [before, setBefore] = useState(filled);
  const [pour, setPour] = useState(false);
  // Only a change pours. What was already on when it appeared is simply full.
  if (before !== filled) {
    setBefore(filled);
    setPour(filled);
  }
  return (
    <span aria-hidden className="relative block">
      <Icon size={17} strokeWidth={1.75} />
      <span className="liquid" data-filled={filled || undefined} data-pour={pour || undefined}>
        <Icon size={17} strokeWidth={1.75} fill="currentColor" />
      </span>
    </span>
  );
}

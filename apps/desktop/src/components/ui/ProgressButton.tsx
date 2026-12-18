import { clsx } from 'clsx';
import { Glyph, type GlyphName } from './Glyph';

interface ProgressButtonProps {
  children: string;
  /** An icon before the text, which moves with the button. */
  icon?: GlyphName;
  /** Work of unknown length is under way. */
  busy: boolean;
  disabled?: boolean;
  type?: 'button' | 'submit';
  onClick?: () => void;
}

/** A primary button that turns into a running bar while it works, and back again. */
export function ProgressButton({
  children,
  icon,
  busy,
  disabled,
  type = 'button',
  onClick,
}: ProgressButtonProps) {
  return (
    <button
      type={type}
      aria-busy={busy}
      disabled={disabled || busy}
      onClick={onClick}
      className={clsx(
        'press lift-primary relative inline-flex h-8 min-w-24 shrink-0 items-center justify-center rounded-control px-3 font-medium whitespace-nowrap text-accent-ink transition duration-150 hover:brightness-110',
        disabled && !busy && 'opacity-45',
      )}
    >
      <span aria-hidden className="progress-shape bg-accent" />
      <span
        className={clsx(
          'relative inline-flex items-center gap-2 transition-opacity duration-150',
          busy && 'opacity-0',
        )}
      >
        {icon && <Glyph name={icon} />}
        {children}
      </span>
    </button>
  );
}

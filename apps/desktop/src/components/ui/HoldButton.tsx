import { useEffect, useId, useRef, useState } from 'react';

/** Also the length of the fill in motion.css. */
const HOLD_MS = 900;

interface HoldButtonProps {
  children: string;
  disabled?: boolean;
  onConfirm: () => void;
}

/**
 * For what cannot be undone: hold it with the mouse, Enter or Space until it is full. Letting go
 * early does nothing. Screen readers and voice control activate it directly, because they cannot
 * hold a button.
 */
export function HoldButton({ children, disabled, onConfirm }: HoldButtonProps) {
  const id = useId();
  const [holding, setHolding] = useState(false);
  const [short, setShort] = useState(false);
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);

  const start = () => {
    if (disabled || holding) return;
    setHolding(true);
    setShort(false);
    timer.current = window.setTimeout(() => {
      setHolding(false);
      onConfirm();
    }, HOLD_MS);
  };
  const stop = () => {
    if (!holding) return;
    window.clearTimeout(timer.current);
    setHolding(false);
    setShort(true);
  };
  const isKey = (key: string) => key === 'Enter' || key === ' ';

  return (
    <div className="flex flex-col items-end">
      <button
        type="button"
        disabled={disabled}
        aria-describedby={id}
        onPointerDown={(event) => {
          if (event.button === 0) start();
        }}
        onPointerUp={stop}
        onPointerLeave={stop}
        onPointerCancel={stop}
        onBlur={stop}
        onKeyDown={(event) => {
          if (!isKey(event.key)) return;
          event.preventDefault();
          if (!event.repeat) start();
        }}
        onKeyUp={(event) => {
          if (!isKey(event.key)) return;
          event.preventDefault();
          stop();
        }}
        onClick={(event) => {
          // Neither a mouse nor a key was involved.
          if (event.detail === 0) onConfirm();
        }}
        className="relative inline-flex h-8 shrink-0 items-center justify-center overflow-hidden rounded-control border border-danger px-3 font-medium whitespace-nowrap text-danger disabled:opacity-45"
      >
        <span aria-hidden data-holding={holding || undefined} className="hold-fill bg-danger/25" />
        <span className="relative">{children}</span>
      </button>
      <p
        id={id}
        className={`mt-1 text-small ${short ? 'font-medium text-danger' : 'text-ink-faint'}`}
      >
        {short ? 'Keep holding until it is full.' : 'Press and hold to confirm.'}
      </p>
    </div>
  );
}

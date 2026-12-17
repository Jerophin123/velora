import { clsx } from 'clsx';

export function Kbd({ children, inverted }: { children: string; inverted?: boolean }) {
  return (
    <kbd
      className={clsx(
        'inline-grid h-[18px] min-w-[18px] place-items-center rounded-[4px] border px-1 font-mono text-micro',
        inverted ? 'border-transparent opacity-70' : 'border-line-strong text-ink-soft',
      )}
    >
      {children}
    </kbd>
  );
}

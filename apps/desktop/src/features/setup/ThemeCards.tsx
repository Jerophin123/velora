import { clsx } from 'clsx';
import { useId, type CSSProperties } from 'react';
import { THEMES } from '@/features/settings/options';
import { useSettings, useUpdateSettings } from '@/features/settings/useSettings';

/** The themes as small drawings of themselves. */
export function ThemeCards() {
  const { theme } = useSettings();
  const update = useUpdateSettings();
  const name = useId();
  return (
    <div role="radiogroup" aria-label="Theme" className="grid grid-cols-3 gap-3">
      {THEMES.map(({ value, label }, index) => (
        <label
          key={value}
          style={{ '--i': index } as CSSProperties}
          className="rise lift group rounded-panel border border-line-strong p-1.5 pb-2.5 transition duration-150 hover:border-ink-faint has-checked:border-accent has-checked:ring-1 has-checked:ring-accent has-focus-visible:outline-2 has-focus-visible:outline-offset-2 has-focus-visible:outline-accent"
        >
          <input
            type="radio"
            name={name}
            checked={theme === value}
            onChange={() => update({ theme: value })}
            className="sr-only"
          />
          <span aria-hidden className="flex h-[88px] overflow-hidden rounded-[9px]">
            {value !== 'dark' && <Drawing scope="on-light" />}
            {value !== 'light' && <Drawing scope="on-dark" />}
          </span>
          <span className="mt-2 block text-center font-medium">{label}</span>
        </label>
      ))}
    </div>
  );
}

function Drawing({ scope }: { scope: string }) {
  return (
    <span className={clsx(scope, 'flex flex-1 bg-desk p-2')}>
      <span className="flex flex-1 flex-col justify-center gap-2 rounded-[6px] bg-sheet px-2.5 shadow-panel">
        <span className="h-1.5 w-3/5 rounded-full bg-ink" />
        <span className="h-1.5 w-full rounded-full bg-line-strong" />
        <span className="h-1.5 w-2/5 rounded-full bg-accent" />
      </span>
    </span>
  );
}

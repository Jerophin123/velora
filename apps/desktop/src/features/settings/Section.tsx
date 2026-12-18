import { useId, type ReactNode } from 'react';

/** A titled card of settings. */
export function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mb-8">
      <h2 className="mb-2 px-1 text-micro font-medium tracking-[0.08em] text-ink-faint uppercase">
        {title}
      </h2>
      <div className="divide-y divide-line rounded-panel border border-line-strong px-4 shadow-panel">
        {children}
      </div>
    </section>
  );
}

interface RowProps {
  label: string;
  hint?: ReactNode;
  children: (labelId: string) => ReactNode;
}

export function Row({ label, hint, children }: RowProps) {
  const id = useId();
  return (
    <div className="flex min-h-13 items-center justify-between gap-6 py-3">
      <div className="min-w-0">
        <div id={id} className="font-medium">
          {label}
        </div>
        {hint && <p className="mt-0.5 text-small text-pretty text-ink-faint">{hint}</p>}
      </div>
      {children(id)}
    </div>
  );
}

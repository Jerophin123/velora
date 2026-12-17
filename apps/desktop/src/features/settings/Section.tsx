import { useId, type ReactNode } from 'react';

export function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mb-9">
      <h2 className="mb-1 border-b border-line-strong pb-2 font-semibold">{title}</h2>
      <div className="divide-y divide-line">{children}</div>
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
    <div className="flex min-h-13 items-center justify-between gap-6 py-2.5">
      <div>
        <div id={id}>{label}</div>
        {hint && <p className="text-small text-pretty text-ink-faint">{hint}</p>}
      </div>
      {children(id)}
    </div>
  );
}

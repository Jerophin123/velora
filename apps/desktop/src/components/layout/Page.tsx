import type { ReactNode } from 'react';

interface PageProps {
  title: string;
  /** One sentence about what is here. */
  intro?: ReactNode;
  actions?: ReactNode;
  wide?: boolean;
  /** For a page that is read at a glance rather than line by line. */
  dashboard?: boolean;
  children: ReactNode;
}

/** Scrolling page used by the non-mail screens. */
export function Page({ title, intro, actions, wide, dashboard, children }: PageProps) {
  const width = dashboard ? 'max-w-[1320px]' : wide ? 'max-w-[980px]' : 'max-w-[720px]';
  return (
    <div className="min-w-0 flex-1 overflow-y-auto">
      <div className={`mx-auto px-6 pt-10 pb-16 ${width}`}>
        <header className="mb-8 flex flex-wrap items-start gap-x-6 gap-y-3">
          <div className="min-w-[240px] flex-1">
            <h1 className="text-title font-semibold">{title}</h1>
            {intro && <p className="mt-1.5 max-w-[60ch] text-pretty text-ink-soft">{intro}</p>}
          </div>
          {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
        </header>
        {children}
      </div>
    </div>
  );
}

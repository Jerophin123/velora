import { useEffect, useState, type ReactNode } from 'react';

/** Quick reads from the local database should not flash a skeleton. */
const PATIENCE_MS = 150;
/** Also the length of the handoff in motion.css. */
const HANDOFF_MS = 420;

interface HandoffProps {
  pending: boolean;
  skeleton: ReactNode;
  children: ReactNode;
}

/** Shows a skeleton while something loads, and lets its shimmer reveal the content. */
export function Handoff({ pending, skeleton, children }: HandoffProps) {
  const [shown, setShown] = useState(false);
  useEffect(() => {
    const timer = window.setTimeout(() => setShown(pending), pending ? PATIENCE_MS : HANDOFF_MS);
    return () => window.clearTimeout(timer);
  }, [pending]);
  const leaving = shown && !pending;
  return (
    <div className="relative flex min-h-0 flex-1 flex-col" aria-busy={pending}>
      <div className={`flex min-h-0 flex-1 flex-col ${leaving ? 'handoff-in' : ''}`}>
        {children}
      </div>
      {shown && (
        <div aria-hidden className={`skeleton ${leaving ? 'handoff-out' : ''}`}>
          {skeleton}
        </div>
      )}
    </div>
  );
}

const Bar = ({ className }: { className: string }) => (
  <span className={`block h-3 rounded-full bg-line ${className}`} />
);

export function ListSkeleton() {
  return Array.from({ length: 12 }, (_, index) => (
    <div key={index} className="flex h-20 flex-col gap-2.5 pt-3.5 pr-6 pl-9">
      <Bar className={index % 3 === 0 ? 'w-2/5' : 'w-1/3'} />
      <Bar className={index % 2 === 0 ? 'w-3/4' : 'w-3/5'} />
      <Bar className="w-11/12" />
    </div>
  ));
}

export function TextSkeleton() {
  return (
    <div className="mx-auto flex max-w-[720px] flex-col gap-4 px-7 pt-7">
      {['w-1/4', 'w-full', 'w-11/12', 'w-full', 'w-2/3', 'w-full', 'w-4/5', 'w-1/3'].map(
        (width, index) => (
          <Bar key={index} className={width} />
        ),
      )}
    </div>
  );
}

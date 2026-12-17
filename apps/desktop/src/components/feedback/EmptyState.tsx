import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';

interface EmptyStateProps {
  icon: LucideIcon;
  title: string;
  children?: ReactNode;
}

export function EmptyState({ icon: Icon, title, children }: EmptyStateProps) {
  return (
    <div className="m-auto flex max-w-[300px] flex-col items-center px-6 py-10 text-center">
      <Icon size={26} strokeWidth={1.25} className="mb-4 text-accent" aria-hidden />
      <p className="font-medium">{title}</p>
      {children && <div className="mt-1.5 text-pretty text-ink-soft">{children}</div>}
    </div>
  );
}

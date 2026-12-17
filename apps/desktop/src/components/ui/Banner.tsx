import type { LucideIcon } from 'lucide-react';
import type { ReactNode } from 'react';

interface BannerProps {
  icon: LucideIcon;
  tone?: 'neutral' | 'danger';
  children: ReactNode;
  actions?: ReactNode;
}

/** A note about something on the screen, with what can be done about it. */
export function Banner({ icon: Icon, tone = 'neutral', children, actions }: BannerProps) {
  return (
    <div
      role={tone === 'danger' ? 'alert' : 'note'}
      className="flex flex-wrap items-center gap-x-3 gap-y-1.5 rounded-control bg-hover px-3 py-2 text-small"
    >
      <Icon
        size={16}
        strokeWidth={1.75}
        aria-hidden
        className={tone === 'danger' ? 'shrink-0 text-danger' : 'shrink-0 text-accent'}
      />
      <div className="selectable min-w-[16ch] flex-1 text-pretty">{children}</div>
      {actions && <div className="flex flex-wrap gap-x-3">{actions}</div>}
    </div>
  );
}

export function TextButton({ children, onClick }: { children: ReactNode; onClick: () => void }) {
  return (
    <button
      type="button"
      onClick={onClick}
      className="font-semibold text-accent underline-offset-3 hover:underline"
    >
      {children}
    </button>
  );
}

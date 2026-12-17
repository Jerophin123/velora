import { clsx } from 'clsx';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import { statusOf } from './status';

const TONES = { good: 'text-accent', busy: 'text-accent', quiet: '', bad: 'text-danger' } as const;

export function StatusLine({ info }: { info: AccountInfo }) {
  const { icon: Icon, label, detail, tone } = statusOf(info);
  return (
    <span className="flex min-w-0 items-start gap-1.5 text-small text-ink-soft">
      <Icon
        size={14}
        strokeWidth={1.75}
        aria-hidden
        className={clsx('mt-0.5 shrink-0', TONES[tone], tone === 'busy' && 'animate-spin')}
      />
      <span className="min-w-0 text-pretty">
        <span className={clsx(tone === 'bad' && 'text-danger')}>{label}</span>
        {detail && <span className="text-ink-faint"> · {detail}</span>}
      </span>
    </span>
  );
}

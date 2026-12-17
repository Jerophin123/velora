import {
  CircleAlert,
  CircleCheck,
  CloudOff,
  KeyRound,
  LoaderCircle,
  type LucideIcon,
} from 'lucide-react';
import { plural, shortTime } from '@/lib/utilities/format';
import type { AccountInfo } from '@/types/generated/AccountInfo';

export interface StatusView {
  /** One of the fixed names for what a connection does. */
  label: string;
  /** More about it, if there is more to say. */
  detail: string;
  icon: LucideIcon;
  tone: 'good' | 'busy' | 'quiet' | 'bad';
}

/** Says what an account is doing. "Up to date" needs a finished check and no unsent change. */
export function statusOf(
  { status, account, pending }: AccountInfo,
  now: Date = new Date(),
): StatusView {
  const time = (ms: number) => shortTime(new Date(ms), now);
  const busy = { icon: LoaderCircle, tone: 'busy' } as const;
  switch (status.state) {
    case 'connecting':
      return { label: status.again ? 'Reconnecting' : 'Connecting', detail: '', ...busy };
    case 'syncing':
      return { label: 'Synchronising', detail: status.mailbox, ...busy };
    case 'idle':
      if (pending > 0) {
        const detail = `${plural(pending, 'change')} not confirmed by the server yet`;
        return { label: 'Synchronising', detail, ...busy };
      }
      return {
        label: account.lastSyncAt === null ? 'Connected' : 'Up to date',
        detail: account.lastSyncAt === null ? '' : `Checked ${time(account.lastSyncAt)}`,
        icon: CircleCheck,
        tone: 'good',
      };
    case 'offline':
      return {
        label: 'Offline',
        detail: `Next try ${time(status.retryAt)}. ${status.message}`,
        icon: CloudOff,
        tone: 'quiet',
      };
    case 'failed':
      return {
        label: 'Sync error',
        detail: `${status.message} Next try ${time(status.retryAt)}.`,
        icon: CircleAlert,
        tone: 'bad',
      };
    case 'needsAuth':
      return {
        label: 'Authentication required',
        detail: status.message,
        icon: KeyRound,
        tone: 'bad',
      };
  }
}

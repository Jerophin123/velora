import { useNavigation } from '@/app/router/navigation';
import { useActions } from '@/features/mail/useActions';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import type { ActivityKind } from '@/types/generated/ActivityKind';
import { plural } from '@/lib/utilities/format';
import type { TimelineEntry } from '@/types/generated/TimelineEntry';
import { KINDS } from './kinds';

const ACTIVITY: Record<ActivityKind, string> = {
  accountConnected: 'Account connected',
  accountRemoved: 'Account removed',
  signInNeeded: 'Sign-in needed',
  syncFailed: 'Could not synchronise',
  syncRecovered: 'Synchronising again',
  syncCompleted: 'New mail arrived',
  sendFailed: 'A message was not sent',
};

interface TimelineRowProps {
  entry: TimelineEntry;
  accounts: AccountInfo[];
  /** For lists that are not divided into days. */
  withDay?: boolean;
}

export function TimelineRow({ entry, accounts, withDay = false }: TimelineRowProps) {
  const { openScreen } = useNavigation.getState();
  const { showId } = useActions();
  const kind = KINDS.find(({ value }) => value === entry.kind);
  const Icon = kind?.icon;
  const account = accounts.find((info) => info.account.id === entry.accountId)?.account.name;
  const { messageId, draftId, activity } = entry;
  const open = messageId
    ? () => void showId(messageId)
    : draftId
      ? () => openScreen('scheduled')
      : activity
        ? () => openScreen('diagnostics')
        : undefined;
  const at = new Date(entry.at);
  const counted = activity === 'syncCompleted' ? Number(entry.detail) : 0;
  const title = !activity
    ? entry.title || 'No subject'
    : counted > 0
      ? `${plural(counted, 'new message')} arrived`
      : ACTIVITY[activity];
  const detail = counted > 0 ? '' : activity ? entry.title || entry.detail : entry.detail;
  return (
    <li>
      <button
        type="button"
        disabled={!open}
        onClick={open}
        className="-mx-2 flex w-[calc(100%+16px)] items-baseline gap-3 rounded-control px-2 py-1.5 text-left enabled:hover:bg-hover"
      >
        <time
          dateTime={at.toISOString()}
          className={`${withDay ? 'w-28' : 'w-16'} shrink-0 text-small text-ink-faint tabular-nums`}
        >
          {at.toLocaleString(undefined, {
            ...(withDay && { day: 'numeric', month: 'short' }),
            hour: 'numeric',
            minute: '2-digit',
          })}
        </time>
        {Icon && (
          <Icon
            size={14}
            strokeWidth={1.75}
            aria-label={kind.label}
            className="shrink-0 translate-y-0.5 text-accent"
          />
        )}
        <span className="min-w-0 flex-1 truncate">
          {title}
          {detail && <span className="text-ink-faint"> · {detail}</span>}
        </span>
        {accounts.length > 1 && account && (
          <span className="max-w-[30%] shrink-0 truncate text-small text-ink-faint">{account}</span>
        )}
      </button>
    </li>
  );
}

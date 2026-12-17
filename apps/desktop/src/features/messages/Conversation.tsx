import { useQuery } from '@tanstack/react-query';
import { useNavigation } from '@/app/router/navigation';
import { conversationQuery } from '@/lib/api/mail';
import { nameOf, plural, shortTime } from '@/lib/utilities/format';
import type { MessageDetail } from '@/types/generated/MessageDetail';

interface ConversationProps {
  message: MessageDetail;
  /** Earlier messages belong above the open one, newer ones below it. */
  side: 'earlier' | 'newer';
}

/** The other messages of a conversation, oldest first. */
export function Conversation({ message, side }: ConversationProps) {
  const { data = [] } = useQuery(conversationQuery(message.id));
  const openMessage = useNavigation((state) => state.openMessage);
  const now = new Date();
  const index = data.findIndex((row) => row.id === message.id);
  if (index === -1) return null;
  const rows = side === 'earlier' ? data.slice(0, index) : data.slice(index + 1);
  if (rows.length === 0) return null;
  return (
    // A short conversation is shown at once, a long one only when asked for.
    <details className="text-small" open={rows.length <= 3}>
      <summary className="w-fit rounded-control font-medium text-accent">
        {plural(rows.length, `${side} message`)} in this conversation
      </summary>
      <ol
        aria-label={side === 'earlier' ? 'Earlier messages' : 'Newer messages'}
        className="mt-1.5 flex flex-col"
      >
        {rows.map((row) => (
          <li key={row.id}>
            <button
              type="button"
              onClick={() => openMessage(row.id)}
              className="flex w-full items-baseline gap-3 rounded-control px-2 py-1 text-left hover:bg-hover"
            >
              <span className={row.read ? 'shrink-0' : 'shrink-0 font-semibold'}>
                {nameOf(row.from)}
              </span>
              <span className="truncate text-ink-faint">{row.preview}</span>
              <span className="ml-auto shrink-0 text-ink-faint tabular-nums">
                {shortTime(new Date(row.receivedAt), now)}
              </span>
            </button>
          </li>
        ))}
      </ol>
    </details>
  );
}

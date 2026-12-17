import { AlarmClock, Paperclip, Star } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { nameOf, people, shortTime } from '@/lib/utilities/format';
import type { MessageSummary } from '@/types/generated/MessageSummary';
import { MessageMenu } from './MessageMenu';
import type { Actions } from './useActions';

interface MessageLineProps {
  message: MessageSummary;
  actions: Actions;
  onOpen: () => void;
  /** Takes the place of the time. */
  when?: ReactNode;
  /** A second line. */
  note?: ReactNode;
  /** Buttons beside the line. */
  children?: ReactNode;
}

/** One message outside the message list, with the same right click. */
export function MessageLine({ message, actions, onOpen, when, note, children }: MessageLineProps) {
  const [menu, setMenu] = useState<DOMRect | null>(null);
  const own = actions.isOwn(message);
  const date = new Date(message.receivedAt);
  return (
    <li className="group flex items-center gap-2">
      <button
        type="button"
        onClick={onOpen}
        onContextMenu={(event) => {
          event.preventDefault();
          const box = event.currentTarget.getBoundingClientRect();
          setMenu(event.detail === 0 ? box : new DOMRect(event.clientX, event.clientY, 0, 0));
        }}
        className="-mx-2 grid min-w-0 flex-1 grid-cols-[8px_minmax(0,1fr)_auto] items-baseline gap-x-2 rounded-control px-2 py-1.5 text-left transition duration-100 hover:bg-hover"
      >
        <span
          role={message.read ? undefined : 'img'}
          aria-label={message.read ? undefined : 'Unread'}
          className={message.read ? '' : 'size-1.5 -translate-y-0.5 rounded-full bg-accent'}
        />
        <span className="flex min-w-0 items-baseline gap-2">
          <span className={`max-w-[45%] shrink-0 truncate ${message.read ? '' : 'font-semibold'}`}>
            {own ? `To ${people(message.to) || 'nobody'}` : nameOf(message.from)}
          </span>
          <span className="truncate text-ink-soft">{message.subject || 'No subject'}</span>
        </span>
        <span className="flex shrink-0 items-center gap-1.5 text-small text-ink-faint tabular-nums">
          {message.followUpAt !== null && <AlarmClock size={12} aria-label="Has a reminder" />}
          {message.starred && (
            <Star size={12} className="fill-current text-accent" aria-label="Starred" />
          )}
          {message.hasAttachments && <Paperclip size={12} aria-label="Has attachments" />}
          {when ?? <time dateTime={date.toISOString()}>{shortTime(date, new Date())}</time>}
        </span>
        {note && <span className="col-start-2 truncate text-small text-ink-faint">{note}</span>}
      </button>
      {children}
      {menu && (
        <MessageMenu
          messages={[message]}
          actions={actions}
          role={null}
          at={menu}
          onOpen={onOpen}
          onClose={() => setMenu(null)}
        />
      )}
    </li>
  );
}

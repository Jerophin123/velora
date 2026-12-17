import { useVirtualizer } from '@tanstack/react-virtual';
import { clsx } from 'clsx';
import {
  AlarmClock,
  Archive,
  Check,
  Clock,
  Forward,
  Mail,
  MailOpen,
  Paperclip,
  Reply,
  Sparkle,
  Star,
  Trash2,
  type LucideIcon,
} from 'lucide-react';
import { useEffect, useId, useMemo, useRef, useState, type MouseEvent } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { MessageMenu, type MenuPage } from '@/features/mail/MessageMenu';
import type { Actions } from '@/features/mail/useActions';
import { useSettings } from '@/features/settings/useSettings';
import { dayGroup, nameOf, people, shortTime, whenTime } from '@/lib/utilities/format';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import type { Label } from '@/types/generated/Label';
import type { MailboxRole } from '@/types/generated/MailboxRole';
import type { MessageSummary } from '@/types/generated/MessageSummary';

const HEIGHT = { comfortable: 80, compact: 52, day: 32 } as const;

interface LineProps {
  /** Show who a message went to rather than who sent it. */
  outgoing: boolean;
  labels: Label[];
  /** Given when messages from several accounts are mixed. */
  accounts: AccountInfo[];
  onOpen: (message: MessageSummary) => void;
}

interface MessageRowsProps extends LineProps {
  messages: MessageSummary[];
  actions: Actions;
  role: MailboxRole | null;
  label: string;
  onEnd: () => void;
}

/** A menu over the list, for one message or for all that are picked. */
interface RowMenu {
  message: MessageSummary;
  at: DOMRect;
  first?: MenuPage;
}

type Item = { day: string } | { message: MessageSummary; index: number };

/**
 * A listbox with one tab stop that only draws the rows in sight. J and K also move through it
 * from anywhere on the screen.
 */
export function MessageRows(props: MessageRowsProps) {
  const { messages, label, actions, role, onOpen, onEnd } = props;
  const { density } = useSettings();
  const { messageId, selected, select, toggleSelected } = useNavigation();
  const baseId = useId();
  const scroller = useRef<HTMLDivElement>(null);
  /** Where a range selection with Shift begins. */
  const anchor = useRef<string | null>(null);
  const [menu, setMenu] = useState<RowMenu | null>(null);

  const { items, now } = useMemo(() => withDays(messages), [messages]);
  // The React Compiler is not used here, so its warning about this hook does not apply.
  // eslint-disable-next-line react-hooks/incompatible-library
  const virtual = useVirtualizer({
    count: items.length,
    getScrollElement: () => scroller.current,
    estimateSize: (index) => HEIGHT[items[index] && 'day' in items[index] ? 'day' : density],
    getItemKey: (index) => {
      const item = items[index];
      return item && 'message' in item ? item.message.id : `${index}`;
    },
    overscan: 8,
  });
  useEffect(() => virtual.measure(), [virtual, density]);

  const openItem = items.findIndex((item) => 'message' in item && item.message.id === messageId);
  useEffect(() => {
    if (openItem !== -1) virtual.scrollToIndex(openItem, { align: 'auto' });
    // Only when another message is opened, not whenever the list changes around it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [messageId]);

  const rows = virtual.getVirtualItems();
  const last = rows.at(-1)?.index ?? 0;
  useEffect(() => {
    if (last >= items.length - 20) onEnd();
    // `onEnd` ignores calls while a page is on its way.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [last, items.length]);

  const pick = (message: MessageSummary, range: boolean) => {
    const start = messages.findIndex((row) => row.id === (anchor.current ?? messageId));
    if (range && start !== -1) {
      const end = messages.indexOf(message);
      const ids = messages.slice(Math.min(start, end), Math.max(start, end) + 1).map((m) => m.id);
      select([...selected, ...ids]);
    } else {
      toggleSelected(message.id);
      anchor.current = message.id;
    }
  };

  /** The menu key has no position of its own, so its menu opens at the open message. */
  const onMenuKey = (event: MouseEvent) => {
    event.preventDefault();
    const message = messages.find((message) => message.id === messageId);
    const row = document.getElementById(`${baseId}-${messageId}`);
    if (message && row) setMenu({ message, at: row.getBoundingClientRect() });
  };
  const chosen =
    menu && selected.has(menu.message.id)
      ? messages.filter((message) => selected.has(message.id))
      : menu && [menu.message];

  return (
    <div
      ref={scroller}
      role="listbox"
      tabIndex={0}
      aria-label={label}
      aria-multiselectable
      onContextMenu={onMenuKey}
      aria-activedescendant={openItem === -1 ? undefined : `${baseId}-${messageId}`}
      onKeyDown={(event) => {
        if (event.ctrlKey || event.metaKey || event.altKey) return;
        const index = messages.findIndex((message) => message.id === messageId);
        const current = messages[index];
        if (event.key === ' ' && current) {
          event.preventDefault();
          pick(current, event.shiftKey);
          return;
        }
        const target = {
          ArrowDown: messages[index + 1],
          ArrowUp: messages[Math.max(0, index - 1)],
          PageDown: messages[Math.min(messages.length - 1, index + 8)],
          PageUp: messages[Math.max(0, index - 8)],
          Home: messages[0],
          End: messages.at(-1),
        }[event.key];
        if (!target) return;
        event.preventDefault();
        if (event.shiftKey && current) {
          select([...selected, current.id, target.id]);
        }
        onOpen(target);
      }}
      className="min-h-0 flex-1 overflow-y-auto px-2 pb-2 focus-visible:-outline-offset-2"
    >
      <div className="relative w-full" style={{ height: virtual.getTotalSize() }}>
        {rows.map((row) => {
          const item = items[row.index];
          if (!item) return null;
          const style = { height: row.size, transform: `translateY(${row.start}px)` };
          if ('day' in item) {
            return (
              <div
                key={row.key}
                aria-hidden
                style={style}
                className="absolute inset-x-0 top-0 flex items-end px-2.5 pb-1 text-small text-ink-faint"
              >
                {item.day}
              </div>
            );
          }
          const { message } = item;
          return (
            <div key={row.key} style={style} className="absolute inset-x-0 top-0">
              <MessageRow
                outgoing={props.outgoing}
                labels={props.labels}
                accounts={props.accounts}
                onOpen={onOpen}
                id={`${baseId}-${message.id}`}
                message={message}
                now={now}
                position={item.index + 1}
                compact={density === 'compact'}
                open={message.id === messageId}
                picked={selected.has(message.id)}
                picking={selected.size > 0}
                onPick={pick}
                onMenu={setMenu}
                quick={
                  <QuickActions
                    message={message}
                    actions={actions}
                    role={role}
                    onSnooze={(at) => setMenu({ message, at, first: 'snooze' })}
                  />
                }
              />
            </div>
          );
        })}
      </div>
      {menu && chosen && (
        <MessageMenu
          key={menu.message.id}
          messages={chosen}
          actions={actions}
          role={role}
          at={menu.at}
          first={menu.first}
          onClose={() => setMenu(null)}
        />
      )}
    </div>
  );
}

/** Messages arrive newest first, so each day group is one consecutive run. */
function withDays(messages: MessageSummary[]): { items: Item[]; now: Date } {
  const now = new Date();
  const items: Item[] = [];
  let day = '';
  for (const [index, message] of messages.entries()) {
    const name = dayGroup(new Date(message.receivedAt), now);
    if (name !== day) items.push({ day: name });
    day = name;
    items.push({ message, index });
  }
  return { items, now };
}

interface RowProps extends LineProps {
  id: string;
  message: MessageSummary;
  now: Date;
  position: number;
  compact: boolean;
  open: boolean;
  picked: boolean;
  picking: boolean;
  onPick: (message: MessageSummary, range: boolean) => void;
  onMenu: (menu: RowMenu) => void;
  /** Appears over the row under the mouse. */
  quick?: React.ReactNode;
}

interface QuickActionsProps {
  message: MessageSummary;
  actions: Actions;
  role: MailboxRole | null;
  onSnooze: (at: DOMRect) => void;
}

/** For the mouse only: the keyboard has a key for each, and the menu key has them all. */
function QuickActions({ message, actions, role, onSnooze }: QuickActionsProps) {
  const ids = [message.id];
  const button = (Icon: LucideIcon, title: string, run: (at: DOMRect) => void) => (
    <button
      type="button"
      tabIndex={-1}
      title={title}
      onMouseDown={(event) => event.preventDefault()}
      onClick={(event) => {
        event.stopPropagation();
        run(event.currentTarget.getBoundingClientRect());
      }}
      className="grid size-7 place-items-center rounded-[6px] text-ink-soft hover:bg-hover hover:text-ink"
    >
      <Icon size={15} strokeWidth={1.75} />
    </button>
  );
  return (
    <span
      aria-hidden
      className="absolute top-1 right-1 hidden rounded-control bg-raised shadow-panel group-hover:flex"
    >
      {role !== 'archive' && button(Archive, 'Archive', () => void actions.archive(ids))}
      {role !== 'trash' && button(Trash2, 'Move to trash', () => void actions.trash(ids))}
      {button(Clock, 'Snooze', onSnooze)}
      {button(
        message.read ? Mail : MailOpen,
        message.read ? 'Mark unread' : 'Mark read',
        () => void actions.read(ids, !message.read),
      )}
    </span>
  );
}

/** One line of a list. The setup shows it too, with example text. */
export function MessageRow({
  id,
  message,
  now,
  compact,
  open,
  picked,
  picking,
  ...props
}: RowProps) {
  const who = props.outgoing ? `To ${people(message.to) || 'nobody yet'}` : nameOf(message.from);
  const date = new Date(message.receivedAt);
  const names = message.labels.flatMap((id) => props.labels.find((l) => l.id === id)?.name ?? []);
  const account =
    props.accounts.length > 1 &&
    props.accounts.find((info) => info.account.id === message.accountId)?.account.name;
  return (
    <div
      id={id}
      role="option"
      aria-selected={open || picked}
      aria-posinset={props.position}
      aria-setsize={-1}
      onClick={(event) => {
        if (event.shiftKey || event.ctrlKey || event.metaKey) props.onPick(message, event.shiftKey);
        else props.onOpen(message);
      }}
      onContextMenu={(event) => {
        // Without a mouse the list itself answers.
        if (event.button !== 2) return;
        event.preventDefault();
        event.stopPropagation();
        props.onMenu({ message, at: new DOMRect(event.clientX, event.clientY, 0, 0) });
      }}
      className={clsx(
        'group relative h-full rounded-control pr-2.5 pl-7 transition-colors duration-100 hover:bg-hover aria-selected:bg-selected',
        compact ? 'py-1.5' : 'py-2',
      )}
    >
      {!message.read && !picking && (
        <span
          role="img"
          aria-label="Unread"
          className={clsx(
            'absolute left-[11px] size-1.5 rounded-full bg-accent group-hover:hidden',
            compact ? 'top-[13px]' : 'top-[15px]',
          )}
        />
      )}
      <span
        // For the mouse only: the keyboard selects with X or Space.
        aria-hidden
        data-testid="pick"
        onClick={(event) => {
          event.stopPropagation();
          props.onPick(message, event.shiftKey);
        }}
        className={clsx(
          'absolute top-0 left-0 w-7 justify-center',
          compact ? 'h-8 pt-2' : 'h-9 pt-2.5',
          picking ? 'flex' : 'hidden group-hover:flex',
        )}
      >
        <span
          className={clsx(
            'grid size-4 place-items-center rounded-[5px] border',
            picked ? 'border-accent bg-accent text-accent-ink' : 'border-ink-faint',
          )}
        >
          {picked && <Check size={12} strokeWidth={3} />}
        </span>
      </span>
      <div className="flex items-baseline gap-2">
        <span className={clsx('truncate', message.read ? 'text-ink-soft' : 'font-semibold')}>
          {who}
        </span>
        {message.threadCount > 1 && (
          <span
            className="shrink-0 text-small text-ink-faint tabular-nums"
            aria-label={`${message.threadCount} messages in this conversation`}
          >
            {message.threadCount}
          </span>
        )}
        <span className="ml-auto flex shrink-0 items-center gap-1.5 text-small text-ink-faint tabular-nums">
          {message.priority && <Sparkle size={12} className="text-accent" aria-label="Priority" />}
          {message.followUpAt !== null && (
            <AlarmClock size={12} className="text-accent" aria-label="Has a reminder" />
          )}
          {message.answered && <Reply size={12} aria-label="Answered" />}
          {message.forwarded && <Forward size={12} aria-label="Forwarded" />}
          {message.starred && (
            <Star size={12} className="fill-current text-accent" aria-label="Starred" />
          )}
          {message.hasAttachments && <Paperclip size={12} aria-label="Has attachments" />}
          {message.snoozedUntil === null ? (
            <time dateTime={date.toISOString()}>{shortTime(date, now)}</time>
          ) : (
            <span className="text-accent">Until {whenTime(new Date(message.snoozedUntil))}</span>
          )}
        </span>
      </div>
      <div className="flex items-center gap-1.5">
        <span className={clsx('truncate', !message.read && 'font-medium')}>
          {message.subject || 'No subject'}
        </span>
        {names.slice(0, 2).map((name) => (
          <span
            key={name}
            className="max-w-24 shrink-0 truncate rounded-full bg-accent-soft px-1.5 text-micro text-accent"
          >
            {name}
          </span>
        ))}
        {names.length > 2 && (
          <span className="shrink-0 text-micro text-accent">+{names.length - 2}</span>
        )}
      </div>
      {!compact && (
        <div className="flex gap-2 text-small text-ink-faint">
          <span className="truncate">{message.preview}</span>
          {account && <span className="ml-auto max-w-[40%] shrink-0 truncate">{account}</span>}
        </div>
      )}
      {!picking && props.quick}
    </div>
  );
}

import {
  AlarmClock,
  CalendarDays,
  ListChecks,
  MailX,
  OctagonAlert,
  Sparkle,
  UserRound,
  type LucideIcon,
} from 'lucide-react';
import { useQuery } from '@tanstack/react-query';
import { useMemo, useState, type ReactNode } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { Banner, TextButton } from '@/components/ui/Banner';
import { Menu, MenuItem, MenuLine } from '@/components/ui/Menu';
import { FollowUpChoices } from '@/features/mail/ActionMenus';
import { CATEGORIES } from '@/features/mail/categories';
import type { Actions } from '@/features/mail/useActions';
import { UnsubscribeDialog } from '@/features/newsletters/UnsubscribeDialog';
import { mailboxesQuery, senderPreferencesQuery } from '@/lib/api/mail';
import { nameOf, plural, whenTime } from '@/lib/utilities/format';
import type { MessageDetail } from '@/types/generated/MessageDetail';
import type { SenderPreference } from '@/types/generated/SenderPreference';
import { findInsights } from './insights';

interface FactsProps {
  message: MessageDetail;
  actions: Actions;
}

/** Says why a message looks like spam, before anything else in it is read. */
export function SpamNotice({ message, actions }: FactsProps) {
  const { data: preferences = [] } = useQuery(senderPreferencesQuery);
  const { data: mailboxes = [] } = useQuery(mailboxesQuery);
  if (message.category !== 'spam') return null;
  const inJunk = mailboxes.some(
    ({ id, role }) => role === 'junk' && message.mailboxIds.includes(id),
  );
  const { email } = message.from;
  const stored = preferences.find((one) => one.email.toLowerCase() === email.toLowerCase());
  const priority = stored?.priority ?? null;
  const ids = [message.id];
  return (
    <Banner
      icon={OctagonAlert}
      tone="danger"
      actions={
        <>
          <TextButton
            onClick={() =>
              void (inJunk
                ? actions.toInbox(ids)
                : actions.prefer(
                    { email, category: null, priority, notSpam: true },
                    `Mail from ${email} is not treated as spam any more.`,
                  ))
            }
          >
            Not spam
          </TextButton>
          {!inJunk && <TextButton onClick={() => void actions.junk(ids)}>Move to spam</TextButton>}
        </>
      }
    >
      {inJunk ? 'This is in your spam mailbox.' : `This looks like spam. ${message.categoryReason}`}{' '}
      Be careful with links, files and requests.
    </Banner>
  );
}

/** How VELORA sorted a message and why, with a way to correct it. */
export function MessageFacts({ message, actions }: FactsProps) {
  const openPerson = useNavigation((state) => state.openPerson);
  const [leaving, setLeaving] = useState(false);
  const own = actions.isOwn(message);
  const category = CATEGORIES.find(({ value }) => value === message.category);
  const { email } = message.from;
  const { data: preferences = [] } = useQuery(senderPreferencesQuery);
  const stored = preferences.find((one) => one.email.toLowerCase() === email.toLowerCase());
  // Both choices are stored together, so the one that is not changed has to come along.
  const prefer = (part: Partial<SenderPreference>, done: string) =>
    void actions.prefer(
      { ...(stored ?? { email, category: null, priority: null, notSpam: false }), ...part },
      done,
    );

  return (
    <div className="flex flex-wrap items-center gap-1.5">
      {category && !own && (
        <Chip icon={category.icon} label={category.label} title={message.categoryReason}>
          {(close) => (
            <>
              <Reason>{message.categoryReason}</Reason>
              <p className="px-2.5 pb-1 text-small text-ink-faint">Always sort this sender as</p>
              {CATEGORIES.map(({ value, label }) => (
                <MenuItem
                  key={value}
                  checked={value === message.category}
                  onSelect={() => {
                    close();
                    prefer({ category: value }, `Mail from ${email} is now sorted as ${label}.`);
                  }}
                >
                  {label}
                </MenuItem>
              ))}
              <MenuLine />
              <MenuItem
                onSelect={() => {
                  close();
                  prefer({ category: null }, `VELORA sorts mail from ${email} by itself again.`);
                }}
              >
                Forget my choice
              </MenuItem>
            </>
          )}
        </Chip>
      )}
      {!own && (
        <Chip
          icon={Sparkle}
          label={message.priority ? 'Priority' : 'Not a priority'}
          title={message.priorityReason}
        >
          {(close) => (
            <>
              {message.priorityReason && <Reason>{message.priorityReason}</Reason>}
              <MenuItem
                onSelect={() => {
                  close();
                  prefer({ priority: true }, `Mail from ${email} is always a priority.`);
                }}
              >
                Always a priority
              </MenuItem>
              <MenuItem
                onSelect={() => {
                  close();
                  prefer({ priority: false }, `Mail from ${email} is never a priority.`);
                }}
              >
                Never a priority
              </MenuItem>
              <MenuItem
                onSelect={() => {
                  close();
                  prefer({ priority: null }, `VELORA decides about mail from ${email} again.`);
                }}
              >
                Let VELORA decide
              </MenuItem>
            </>
          )}
        </Chip>
      )}
      {message.followUpAt !== null && (
        <Chip
          icon={AlarmClock}
          label={`Reminder ${whenTime(new Date(message.followUpAt))}`}
          title="Change the reminder"
        >
          {(close) => <FollowUpChoices messages={[message]} actions={actions} close={close} />}
        </Chip>
      )}
      {!own && email && (
        <Plain icon={UserRound} onClick={() => openPerson(email)}>
          About {nameOf(message.from)}
        </Plain>
      )}
      {/* An answer would only tell a spammer that someone reads this. */}
      {message.unsubscribes && message.category !== 'spam' && (
        <Plain icon={MailX} onClick={() => setLeaving(true)}>
          Unsubscribe…
        </Plain>
      )}
      {leaving && <UnsubscribeDialog sender={message.from} onClose={() => setLeaving(false)} />}
    </div>
  );
}

const CHIP =
  'inline-flex h-7 max-w-[240px] items-center gap-1.5 rounded-full border border-line-strong px-2.5 text-small text-ink-soft transition duration-150 hover:bg-hover hover:text-ink';

interface ChipProps {
  icon: LucideIcon;
  label: string;
  title: string;
  children: (close: () => void) => ReactNode;
}

function Chip({ icon: Icon, label, title, children }: ChipProps) {
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null);
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        ref={setAnchor}
        type="button"
        title={title || undefined}
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(!open)}
        className={CHIP}
      >
        <Icon size={13} strokeWidth={1.75} className="shrink-0 text-accent" aria-hidden />
        <span className="truncate">{label}</span>
      </button>
      {open && (
        <Menu label={label} anchor={anchor} onClose={() => setOpen(false)}>
          {children(() => setOpen(false))}
        </Menu>
      )}
    </>
  );
}

function Plain(props: { icon: LucideIcon; onClick: () => void; children: ReactNode }) {
  return (
    <button type="button" onClick={props.onClick} className={CHIP}>
      <props.icon size={13} strokeWidth={1.75} className="shrink-0 text-accent" aria-hidden />
      <span className="truncate">{props.children}</span>
    </button>
  );
}

const Reason = ({ children }: { children: string }) => (
  <p className="max-w-[280px] px-2.5 pt-1 pb-2 text-small text-pretty text-ink-soft">{children}</p>
);

/** Dates and requests in the text, with a reminder one click away. */
export function MessageInsights({ message, actions }: FactsProps) {
  const { dates, requests } = useMemo(
    () => findInsights(message.text, message.receivedAt),
    [message.text, message.receivedAt],
  );
  const [now] = useState(() => Date.now());
  // Bulk mail is full of dates and requests that are not meant for this person.
  const personal = message.category === 'people' || message.category === 'work';
  if (!personal || dates.length + requests.length === 0) return null;
  const parts = [
    dates.length > 0 && plural(dates.length, 'date'),
    requests.length > 0 && plural(requests.length, 'request'),
  ];
  return (
    <details className="text-small">
      <summary className="w-fit rounded-control font-medium text-accent">
        {parts.filter(Boolean).join(' and ')} in this message
      </summary>
      <ul className="mt-1.5 flex flex-col gap-1.5">
        {dates.map(({ text, at }) => (
          <li key={at} className="flex flex-wrap items-center gap-x-2.5">
            <CalendarDays size={14} strokeWidth={1.75} className="text-accent" aria-hidden />
            <span>{whenTime(new Date(at))}</span>
            <span className="text-ink-faint">“{text}”</span>
            {at > now && (
              <TextButton onClick={() => void actions.remind([message], at, text)}>
                Remind me then
              </TextButton>
            )}
          </li>
        ))}
        {requests.map((request) => (
          <li key={request} className="flex items-start gap-2.5">
            <ListChecks
              size={14}
              strokeWidth={1.75}
              className="mt-0.5 shrink-0 text-accent"
              aria-hidden
            />
            <span className="selectable text-pretty">{request}</span>
          </li>
        ))}
      </ul>
    </details>
  );
}

import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Ellipsis, MailX, Newspaper } from 'lucide-react';
import { useState } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorState } from '@/components/feedback/ErrorState';
import { WaitingPage } from '@/components/feedback/Handoff';
import { Page } from '@/components/layout/Page';
import { Confirm } from '@/components/ui/Confirm';
import { IconButton } from '@/components/ui/IconButton';
import { MenuItem, MenuLine } from '@/components/ui/Menu';
import { MenuButton } from '@/components/ui/MenuButton';
import { SearchInput } from '@/components/ui/SearchInput';
import { Select } from '@/components/ui/TextField';
import { categoryLabel } from '@/features/mail/categories';
import { useActions } from '@/features/mail/useActions';
import { attempt } from '@/lib/api/attempt';
import { MAIL, newslettersQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { nameOf, plural, shortTime } from '@/lib/utilities/format';
import { useToasts } from '@/stores/toasts';
import type { CleanUp } from '@/types/generated/CleanUp';
import type { Newsletter } from '@/types/generated/Newsletter';
import { UnsubscribeDialog } from './UnsubscribeDialog';

type Order = 'recent' | 'most' | 'unread';
const ORDERS: readonly { value: Order; label: string }[] = [
  { value: 'recent', label: 'Latest first' },
  { value: 'most', label: 'Most messages' },
  { value: 'unread', label: 'Most unread' },
];
const RANK: Record<Order, (sender: Newsletter) => number> = {
  recent: (sender) => sender.lastAt,
  most: (sender) => sender.total,
  unread: (sender) => sender.unread,
};

const CLEAN_UPS: readonly { how: CleanUp; label: string; text: string }[] = [
  { how: 'keepLatest', label: 'Archive all but the latest', text: 'archived' },
  { how: 'archive', label: 'Archive everything', text: 'archived' },
  { how: 'markRead', label: 'Mark everything as read', text: 'marked as read' },
  { how: 'trash', label: 'Move everything to the trash…', text: 'moved to the trash' },
];

/** Senders of bulk mail, with what they sent and ways to deal with it. */
export function NewslettersScreen() {
  const { data, error, refetch } = useQuery(newslettersQuery);
  const [typed, setTyped] = useState('');
  const [order, setOrder] = useState<Order>('recent');
  if (error) {
    return (
      <div className="m-auto p-8">
        <ErrorState
          title="Newsletters could not be read"
          message={error.message}
          onRetry={() => void refetch()}
        />
      </div>
    );
  }
  if (!data) return <WaitingPage wide title="Newsletters" />;
  const search = typed.trim().toLowerCase();
  const senders = data
    .filter(({ sender }) => `${sender.name} ${sender.email}`.toLowerCase().includes(search))
    .toSorted((a, b) => RANK[order](b) - RANK[order](a));
  return (
    <Page
      wide
      title="Newsletters"
      intro="Senders whose messages are marked as bulk mail or offer a way to unsubscribe."
    >
      {data.length === 0 ? (
        <EmptyState icon={Newspaper} title="No newsletters found" />
      ) : (
        <>
          <div className="mb-5 flex flex-wrap gap-3">
            <SearchInput
              label="Find a sender"
              value={typed}
              onChange={setTyped}
              className="min-w-[200px] flex-1"
            />
            <Select
              bare
              label="Order"
              className="w-44"
              value={order}
              options={ORDERS}
              onChange={setOrder}
            />
          </div>
          <ul aria-label="Senders" className="divide-y divide-line border-y border-line">
            {senders.map((newsletter) => (
              <Entry key={newsletter.sender.email} newsletter={newsletter} />
            ))}
          </ul>
        </>
      )}
    </Page>
  );
}

function Entry({ newsletter }: { newsletter: Newsletter }) {
  const client = useQueryClient();
  const { openSearch, openScreen } = useNavigation.getState();
  const actions = useActions();
  const [asking, setAsking] = useState<'unsubscribe' | 'trash' | null>(null);
  const { sender } = newsletter;
  const name = nameOf(sender);

  const cleanUp = async (how: CleanUp, text: string) => {
    const result = await attempt(call('newsletter_clean_up', { sender: sender.email, how }));
    await refresh(client, ...MAIL);
    if (!result) return;
    const undo = async () => {
      for (const { mailboxId, ids } of result.undo) {
        const action = { type: 'move', mailboxId } as const;
        await attempt(call('messages_act', { ids, action, from: null }));
      }
      await refresh(client, ...MAIL);
    };
    useToasts.getState().show(`${plural(result.changed, 'message')} ${text}.`, {
      ...(result.undo.length > 0 && { action: { label: 'Undo', run: () => void undo() } }),
    });
  };
  const facts = [
    plural(newsletter.total, 'message'),
    newsletter.unread > 0 && `${newsletter.unread} unread`,
    `${newsletter.recent} in the last 30 days`,
    newsletter.repeated > 0 && `${newsletter.repeated} with a repeated subject`,
    newsletter.category !== 'newsletters' && `sorted as ${categoryLabel(newsletter.category)}`,
  ];
  return (
    <li aria-label={name} className="flex items-center gap-3 py-2.5">
      <button
        type="button"
        onClick={() => openSearch(`from:${sender.email}`)}
        className="min-w-0 flex-1 rounded-control text-left"
      >
        <span className="flex items-baseline gap-2">
          <span className="shrink-0 truncate font-medium">{name}</span>
          <span className="truncate text-small text-ink-faint">{sender.email}</span>
          <span className="ml-auto shrink-0 text-small text-ink-faint">
            {shortTime(new Date(newsletter.lastAt), new Date())}
          </span>
        </span>
        <span className="block truncate text-small text-ink-soft">
          {newsletter.lastSubject || 'No subject'}
        </span>
        <span className="block text-small text-ink-faint">{facts.filter(Boolean).join(' · ')}</span>
      </button>
      {newsletter.unsubscribes && (
        <IconButton
          icon={MailX}
          label={`Ways to unsubscribe from ${name}`}
          onClick={() => setAsking('unsubscribe')}
        />
      )}
      <MenuButton icon={Ellipsis} label={`Clean up ${name}`}>
        {(close) => (
          <>
            <p className="px-2.5 pt-1 pb-1.5 text-small text-ink-faint">
              {plural(newsletter.inInbox, 'message')} in your inboxes
            </p>
            {CLEAN_UPS.map(({ how, label, text }) => (
              <MenuItem
                key={how}
                danger={how === 'trash'}
                disabled={newsletter.inInbox === 0}
                onSelect={() => {
                  close();
                  if (how === 'trash') setAsking('trash');
                  else void cleanUp(how, text);
                }}
              >
                {label}
              </MenuItem>
            ))}
            <MenuLine />
            <MenuItem
              onSelect={() => {
                close();
                void actions.prefer(
                  { email: sender.email, category: 'people', priority: null, notSpam: false },
                  `${name} is no longer treated as a newsletter.`,
                );
              }}
            >
              Not a newsletter
            </MenuItem>
            <MenuItem
              onSelect={() => {
                close();
                openScreen('rules');
              }}
            >
              Make a rule…
            </MenuItem>
          </>
        )}
      </MenuButton>
      {asking === 'unsubscribe' && (
        <UnsubscribeDialog sender={sender} onClose={() => setAsking(null)} />
      )}
      {asking === 'trash' && (
        <Confirm
          title={`Move everything from ${name} to the trash?`}
          action="Move to trash"
          onClose={() => setAsking(null)}
          onConfirm={() => cleanUp('trash', 'moved to the trash')}
        >
          {plural(newsletter.inInbox, 'message')} in your inboxes. The sender is not told and may go
          on writing.
        </Confirm>
      )}
    </li>
  );
}

import { useQuery } from '@tanstack/react-query';
import {
  Archive,
  Inbox,
  Mail,
  MailOpen,
  OctagonAlert,
  Search,
  SearchX,
  SlidersHorizontal,
  Star,
  Trash2,
  X,
} from 'lucide-react';
import { useEffect, useRef, type RefObject } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorState } from '@/components/feedback/ErrorState';
import { Handoff, ListSkeleton } from '@/components/feedback/Handoff';
import { Banner, TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { IconButton } from '@/components/ui/IconButton';
import { Segmented } from '@/components/ui/Segmented';
import { ActionMenus, type OpenMenu } from '@/features/mail/ActionMenus';
import type { Actions } from '@/features/mail/useActions';
import type { useMessages } from '@/features/mail/useMessages';
import { isOutgoing, viewTitle } from '@/features/mail/views';
import { useFocusMode } from '@/features/focus/focusMode';
import { useSettings } from '@/features/settings/useSettings';
import { keyLabel, useKeys, type ActionName } from '@/features/shortcuts/shortcuts';
import { accountsQuery, inboxKindsQuery, labelsQuery, mailboxesQuery } from '@/lib/api/mail';
import { plural } from '@/lib/utilities/format';
import type { ListFilter } from '@/types/generated/ListFilter';
import type { MailView } from '@/types/generated/MailView';
import type { MailboxRole } from '@/types/generated/MailboxRole';
import type { MessageSummary } from '@/types/generated/MessageSummary';
import { AccountNotices } from './AccountNotices';
import { CategoryTabs } from './CategoryTabs';
import { DeleteForever } from './DeleteForever';
import { MessageRows } from './MessageRows';
import { SearchFilters } from './SearchFilters';
import { ViewMenu } from './ViewMenu';

const FILTERS: readonly { value: ListFilter; label: string }[] = [
  { value: 'all', label: 'All' },
  { value: 'unread', label: 'Unread' },
  { value: 'attachments', label: 'Files' },
];

interface MessageListProps {
  list: ReturnType<typeof useMessages>;
  picked: MessageSummary[];
  actions: Actions;
  /** The role of the mailbox that is shown, if it has one. */
  role: MailboxRole | null;
  searchRef: RefObject<HTMLInputElement | null>;
  menu: OpenMenu;
  onMenu: (menu: OpenMenu) => void;
}

export function MessageList(props: MessageListProps) {
  const { list, picked, actions, role, searchRef, menu, onMenu } = props;
  const { view, query, filter, searching } = useNavigation();
  const { setQuery, setFilter, setSearching } = useNavigation();
  const header = useRef<HTMLElement>(null);
  useEffect(() => {
    if (!searching) return;
    const dismiss = (event: PointerEvent) => {
      if (event.target instanceof Node && !header.current?.contains(event.target))
        setSearching(false);
    };
    document.addEventListener('pointerdown', dismiss);
    return () => document.removeEventListener('pointerdown', dismiss);
  }, [searching, setSearching]);
  const { smartInbox } = useSettings();
  const focus = useFocusMode();
  const { data: accounts = [] } = useQuery(accountsQuery);
  const { data: mailboxes = [] } = useQuery(mailboxesQuery);
  const { data: labels = [] } = useQuery(labelsQuery);
  const title = viewTitle(view, { accounts, mailboxes, labels });
  const sorted =
    view.kind === 'priority' ||
    view.kind === 'category' ||
    (view.kind === 'unified' && view.role === 'inbox');

  return (
    <section aria-label={title} className="flex min-h-0 flex-1 flex-col">
      <header
        ref={header}
        onKeyDownCapture={(event) => {
          if (searching && event.key === 'Escape' && !event.nativeEvent.isComposing) {
            event.preventDefault();
            event.stopPropagation();
            setSearching(false);
            searchRef.current?.focus();
          }
        }}
        className="px-4 pt-4 pb-3"
      >
        {picked.length > 0 ? (
          <SelectionBar
            picked={picked}
            actions={actions}
            inTrash={role === 'trash'}
            menu={menu}
            onMenu={onMenu}
          />
        ) : (
          <div className="mb-3 flex min-h-8 items-center gap-2">
            <h1 className="mr-auto truncate text-title font-semibold">{title}</h1>
            <IconButton
              icon={SlidersHorizontal}
              label={searching ? 'Hide search filters' : 'Search filters'}
              aria-expanded={searching}
              onClick={() => setSearching(!searching)}
            />
            <ViewMenu view={view} mailboxes={mailboxes} />
          </div>
        )}
        <div className="relative flex h-8 items-center">
          <Segmented label="Show" value={filter} options={FILTERS} onChange={setFilter} />
          <div className="search-field" data-searching={query !== '' || undefined}>
            <Search
              size={15}
              className="pointer-events-none absolute top-1/2 left-2 -translate-y-1/2 text-ink-soft"
              aria-hidden
            />
            <input
              ref={searchRef}
              type="text"
              role="searchbox"
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              onKeyDown={(event) => {
                if (event.key !== 'Escape') return;
                event.preventDefault();
                if (query) setQuery('');
                else event.currentTarget.blur();
              }}
              placeholder={`Search ${title.toLowerCase()}`}
              aria-label={`Search ${title}`}
              title="Also understands from:, to:, subject:, in:, label:, has:attachment, is:unread, larger:5mb, after:yesterday and before:2026-01-31"
              className="h-8 w-full rounded-control border border-line-strong bg-transparent placeholder:text-ink-faint focus:border-accent focus:outline-none"
            />
            {query && (
              <IconButton
                icon={X}
                label="Clear search"
                onClick={() => {
                  setQuery('');
                  setSearching(false);
                }}
                className="absolute! top-0 right-0"
              />
            )}
          </div>
        </div>
        {searching && <SearchFilters />}
        {smartInbox && sorted && !focus.active && !searching && picked.length === 0 && (
          <CategoryTabs view={view} />
        )}
      </header>
      <AccountNotices accounts={accounts} />
      <SpamNotice view={view} role={role} />
      <Handoff pending={list.isPending} skeleton={<ListSkeleton />}>
        {list.error ? (
          <div className="m-auto p-6">
            <ErrorState
              title="Messages could not be read"
              message={list.error.message}
              onRetry={() => void list.refetch()}
            />
          </div>
        ) : list.messages.length > 0 ? (
          <MessageRows
            key={JSON.stringify([view, filter])}
            messages={list.messages}
            outgoing={isOutgoing(view, mailboxes)}
            labels={labels}
            accounts={view.kind === 'mailbox' ? [] : accounts}
            label={title}
            actions={actions}
            role={role}
            onOpen={actions.open}
            onEnd={() => {
              if (list.hasNextPage && !list.isFetchingNextPage) void list.fetchNextPage();
            }}
          />
        ) : (
          !list.isPending && (
            <NoMessages
              connected={accounts.length > 0}
              syncing={accounts.some((info) => info.status.state === 'syncing')}
              filtered={query !== '' || filter !== 'all'}
            />
          )
        )}
      </Handoff>
    </section>
  );
}

/** Points from the spam mailbox to what only looks like spam, and explains that list. */
function SpamNotice({ view, role }: { view: MailView; role: MailboxRole | null }) {
  const openView = useNavigation((state) => state.openView);
  const { data: kinds = [] } = useQuery(inboxKindsQuery);
  const count = kinds.find(({ category }) => category === 'spam')?.total ?? 0;
  const here = view.kind === 'category' && view.category === 'spam';
  if (count === 0 || !(here || role === 'junk')) return null;
  return (
    <div className="px-4 pb-3">
      <Banner
        icon={OctagonAlert}
        actions={
          !here && (
            <TextButton onClick={() => openView({ kind: 'category', category: 'spam' })}>
              Show
            </TextButton>
          )
        }
      >
        {here
          ? 'These look like spam, but are still in your inboxes. Mark them as spam to move them, or open one to see why it is here.'
          : `${plural(count, 'message')} in your inboxes ${count === 1 ? 'looks' : 'look'} like spam.`}
      </Banner>
    </div>
  );
}

function NoMessages(props: { connected: boolean; syncing: boolean; filtered: boolean }) {
  const { setQuery, setFilter, openSettings } = useNavigation();
  if (!props.connected) {
    return (
      <EmptyState icon={Inbox} title="No account connected">
        <p>Your mail will appear here once an account is connected.</p>
        <Button variant="primary" className="mt-4" onClick={() => openSettings('accounts')}>
          Add an account
        </Button>
      </EmptyState>
    );
  }
  if (props.filtered) {
    return (
      <EmptyState icon={SearchX} title="No matches">
        <Button
          className="mt-3"
          onClick={() => {
            setQuery('');
            setFilter('all');
          }}
        >
          Show everything
        </Button>
      </EmptyState>
    );
  }
  return props.syncing ? (
    <EmptyState icon={Inbox} title="Fetching your mail">
      Messages appear here as they arrive.
    </EmptyState>
  ) : (
    <EmptyState icon={Inbox} title="Nothing here" />
  );
}

interface SelectionBarProps {
  picked: MessageSummary[];
  actions: Actions;
  inTrash: boolean;
  menu: OpenMenu;
  onMenu: (menu: OpenMenu) => void;
}

function SelectionBar({ picked, actions, inTrash, menu, onMenu }: SelectionBarProps) {
  const select = useNavigation((state) => state.select);
  const keys = useKeys();
  const key = (name: ActionName) => ({ shortcut: keyLabel(keys[name]) });
  const ids = picked.map((message) => message.id);
  const unread = picked.some((message) => !message.read);
  const starred = picked.every((message) => message.starred);
  return (
    <div className="mb-3">
      <div className="flex h-8 items-center gap-2">
        <IconButton
          icon={X}
          label="Deselect all"
          shortcut="Esc"
          className="-ml-2"
          onClick={() => select([])}
        />
        <p role="status" className="font-semibold">
          {picked.length} selected
        </p>
      </div>
      <div role="toolbar" aria-label="Actions on the selection" className="-ml-2 flex flex-wrap">
        <IconButton
          icon={Archive}
          label="Archive"
          {...key('archive')}
          onClick={() => void actions.archive(ids)}
        />
        {inTrash ? (
          <DeleteForever ids={ids} actions={actions} />
        ) : (
          <IconButton
            icon={Trash2}
            label="Move to trash"
            {...key('trash')}
            onClick={() => void actions.trash(ids)}
          />
        )}
        <IconButton
          icon={OctagonAlert}
          label="Mark as spam"
          {...key('junk')}
          onClick={() => void actions.junk(ids)}
        />
        <IconButton
          icon={unread ? MailOpen : Mail}
          label={unread ? 'Mark read' : 'Mark unread'}
          {...key('read')}
          onClick={() => void actions.read(ids, unread)}
        />
        <IconButton
          icon={Star}
          label={starred ? 'Remove star' : 'Star'}
          {...key('star')}
          filled={starred}
          onClick={() => void actions.star(ids, !starred)}
        />
        <ActionMenus messages={picked} actions={actions} open={menu} onOpen={onMenu} />
      </div>
    </div>
  );
}

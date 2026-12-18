import { useInfiniteQuery, useQuery, useQueryClient } from '@tanstack/react-query';
import {
  Inbox,
  MessagesSquare,
  PenLine,
  RefreshCw,
  SlidersHorizontal,
  Sparkles,
} from 'lucide-react';
import { useState, type ComponentType } from 'react';
import { INBOX, useNavigation } from '@/app/router/navigation';
import { EmptyState } from '@/components/feedback/EmptyState';
import { Page } from '@/components/layout/Page';
import { Button } from '@/components/ui/Button';
import { StatusLine } from '@/features/accounts/StatusLine';
import { useCompose } from '@/features/compose/composeStore';
import { Suggestion } from '@/features/followUps/FollowUpsScreen';
import { useChat } from '@/features/chat/chatStore';
import { dueLabel, useFollowUps } from '@/features/followUps/useFollowUps';
import { useGenerate } from '@/features/generate/generateStore';
import { MessageLine } from '@/features/mail/MessageLine';
import { useActions } from '@/features/mail/useActions';
import { useSettings } from '@/features/settings/useSettings';
import { TimelineRow } from '@/features/timeline/TimelineRow';
import { useNow } from '@/hooks/useNow';
import { attempt } from '@/lib/api/attempt';
import { accountsQuery, draftsQuery, latestQuery, refresh, timelineQuery } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { people, shortTime, whenTime } from '@/lib/utilities/format';
import type { FollowUpKind } from '@/types/generated/FollowUpKind';
import type { HomeSection } from '@/types/generated/HomeSection';
import type { ListFilter } from '@/types/generated/ListFilter';
import type { MailView } from '@/types/generated/MailView';
import { ArrangeDialog } from './ArrangeDialog';
import { Categories, Senders, Traffic } from './Charts';
import { Part } from './Part';
import { Tiles } from './Tiles';

const greeting = (hour: number) =>
  hour < 5
    ? 'Good night'
    : hour < 12
      ? 'Good morning'
      : hour < 18
        ? 'Good afternoon'
        : 'Good evening';

/** What needs attention across all accounts. Every line is a stored message or record. */
export function HomeScreen() {
  const { homeSections } = useSettings();
  const openSettings = useNavigation((state) => state.openSettings);
  const { data: accounts } = useQuery(accountsQuery);
  const [arranging, setArranging] = useState(false);
  const now = new Date(useNow());
  return (
    <Page
      dashboard
      title={greeting(now.getHours())}
      intro={
        <>
          {now.toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' })}
          <Freshness />
        </>
      }
      actions={
        <>
          <QuickActions />
          <Button variant="ghost" onClick={() => setArranging(true)}>
            <SlidersHorizontal size={15} strokeWidth={1.75} aria-hidden />
            Arrange
          </Button>
        </>
      }
    >
      {accounts?.length === 0 ? (
        <EmptyState icon={Inbox} title="No account connected">
          <p>What needs your attention appears here once an account is connected.</p>
          <Button variant="primary" className="mt-4" onClick={() => openSettings('accounts')}>
            Add an account
          </Button>
        </EmptyState>
      ) : (
        <>
          <Tiles />
          {homeSections.length === 0 ? (
            <EmptyState icon={SlidersHorizontal} title="Everything is hidden">
              <Button className="mt-3" onClick={() => setArranging(true)}>
                Choose what to show
              </Button>
            </EmptyState>
          ) : (
            <div className="gap-x-4 [column-fill:balance] min-[1080px]:columns-2">
              {homeSections.map((section) => {
                const Content = CONTENT[section];
                return <Content key={section} />;
              })}
            </div>
          )}
        </>
      )}
      {arranging && <ArrangeDialog onClose={() => setArranging(false)} />}
    </Page>
  );
}

/** How old the numbers are. Never says more than what the accounts report. */
function Freshness() {
  const { data: accounts = [] } = useQuery(accountsQuery);
  const now = new Date(useNow());
  const times = accounts.flatMap(({ account }) => account.lastSyncAt ?? []);
  // The oldest one counts, because the numbers are about all accounts.
  if (times.length === 0 || times.length < accounts.length) return null;
  return <> · Mail last checked {shortTime(new Date(Math.min(...times)), now)}</>;
}

/** Long enough to be seen as a turn, also when every account answers at once. */
const CHECK_MS = 900;

function QuickActions() {
  const client = useQueryClient();
  const start = useCompose((state) => state.start);
  const { data: accounts = [] } = useQuery(accountsQuery);
  const [checking, setChecking] = useState(false);
  // Also turns while an account fetches mail by itself.
  const busy =
    checking ||
    accounts.some(({ status }) => status.state === 'syncing' || status.state === 'connecting');
  const sync = async () => {
    setChecking(true);
    const shown = new Promise((done) => window.setTimeout(done, CHECK_MS));
    await attempt(call('sync_now', { account: null }));
    await Promise.all([refresh(client, 'accounts'), shown]);
    setChecking(false);
  };
  const actions = [
    { icon: PenLine, label: 'Write', run: () => void start('new') },
    { icon: Sparkles, label: 'Generate', run: () => useGenerate.getState().setOpen(true) },
    { icon: MessagesSquare, label: 'Ask VELORA', run: () => useChat.getState().setOpen(true) },
  ];
  return (
    <div role="group" aria-label="Quick actions" className="flex flex-wrap gap-2">
      {actions.map(({ icon: Icon, label, run }) => (
        <Button key={label} onClick={run}>
          <Icon size={15} strokeWidth={1.75} aria-hidden />
          {label}
        </Button>
      ))}
      <Button aria-busy={busy} onClick={() => !checking && void sync()}>
        <RefreshCw
          size={15}
          strokeWidth={1.75}
          aria-hidden
          className={busy ? 'checking-mail' : undefined}
        />
        Check for mail
      </Button>
    </div>
  );
}

interface MessagesProps {
  section: HomeSection;
  view: MailView;
  filter?: ListFilter;
  empty: string;
  when?: 'snoozed';
}

function Messages({ section, view, filter = 'all', empty, when }: MessagesProps) {
  const openView = useNavigation((state) => state.openView);
  const actions = useActions();
  const { data, error } = useQuery(latestQuery(view, filter, 6));
  return (
    <Part
      section={section}
      more={() => openView(view)}
      empty={error ? error.message : data?.length === 0 ? empty : null}
      pending={!data}
    >
      {data?.map((message) => (
        <MessageLine
          key={message.id}
          message={message}
          actions={actions}
          onOpen={() => actions.show(message, view)}
          {...(when &&
            message.snoozedUntil !== null && {
              when: `Until ${whenTime(new Date(message.snoozedUntil))}`,
            })}
        />
      ))}
    </Part>
  );
}

function Waiting({
  section,
  kind,
  empty,
}: {
  section: HomeSection;
  kind: FollowUpKind;
  empty: string;
}) {
  const openScreen = useNavigation((state) => state.openScreen);
  const followUps = useFollowUps();
  const actions = useActions();
  const now = useNow();
  const open = followUps.open.filter((followUp) => followUp.kind === kind).slice(0, 5);
  const suggestions = followUps.suggestions
    .filter((suggestion) => suggestion.kind === kind)
    .slice(0, 3);
  return (
    <Part
      section={section}
      more={() => openScreen('followUps')}
      empty={open.length + suggestions.length === 0 ? empty : null}
    >
      {open.map((followUp) => {
        const due = dueLabel(followUp.dueAt, now);
        return (
          <Line
            key={followUp.id}
            title={followUp.subject || 'No subject'}
            detail={people(followUp.people)}
            aside={due.text}
            alarming={due.overdue}
            onClick={() => void actions.showId(followUp.messageId)}
          />
        );
      })}
      {suggestions.map((suggestion) => (
        <Suggestion
          key={suggestion.message.id}
          suggestion={suggestion}
          followUps={followUps}
          actions={actions}
        />
      ))}
    </Part>
  );
}

interface LineProps {
  title: string;
  detail: string;
  aside: string;
  alarming?: boolean;
  onClick: () => void;
}

function Line({ title, detail, aside, alarming, onClick }: LineProps) {
  return (
    <li>
      <button
        type="button"
        onClick={onClick}
        className="-mx-2 flex w-[calc(100%+16px)] items-baseline gap-2 rounded-box py-1.5 pr-2 pl-6 text-left transition duration-100 hover:bg-hover"
      >
        <span className="shrink-0 truncate font-medium">{title}</span>
        <span className="truncate text-ink-faint">{detail}</span>
        <span
          className={`ml-auto shrink-0 text-small ${alarming ? 'font-medium text-danger' : 'text-ink-faint'}`}
        >
          {aside}
        </span>
      </button>
    </li>
  );
}

function Scheduled() {
  const openScreen = useNavigation((state) => state.openScreen);
  const { data = [] } = useQuery(draftsQuery);
  const waiting = data
    .filter((draft) => draft.state === 'queued' && draft.sendAt !== null)
    .toSorted((a, b) => (a.sendAt ?? 0) - (b.sendAt ?? 0));
  const open = () => openScreen('scheduled');
  return (
    <Part
      section="scheduled"
      more={open}
      empty={waiting.length === 0 ? 'No message is waiting to be sent.' : null}
    >
      {waiting.slice(0, 5).map((draft) => (
        <Line
          key={draft.id}
          title={draft.content.subject || 'No subject'}
          detail={people(draft.content.to)}
          aside={whenTime(new Date(draft.sendAt ?? 0))}
          onClick={open}
        />
      ))}
    </Part>
  );
}

function Drafts() {
  const openScreen = useNavigation((state) => state.openScreen);
  const openDraft = useCompose((state) => state.openDraft);
  const { data = [] } = useQuery(draftsQuery);
  const failed = data.filter(({ state }) => state === 'failed' || state === 'uncertain');
  const editing = data.filter(({ state }) => state === 'editing');
  const now = new Date();
  return (
    <Part
      section="drafts"
      more={() => openScreen('drafts')}
      empty={failed.length + editing.length === 0 ? 'Nothing is unfinished.' : null}
    >
      {[...failed, ...editing].slice(0, 5).map((draft) => (
        <Line
          key={draft.id}
          title={draft.content.subject || 'No subject'}
          detail={people(draft.content.to) || 'No recipients yet'}
          aside={draft.state === 'editing' ? shortTime(new Date(draft.updatedAt), now) : 'Not sent'}
          alarming={draft.state !== 'editing'}
          onClick={() => openDraft(draft.id)}
        />
      ))}
    </Part>
  );
}

function Accounts() {
  const openScreen = useNavigation((state) => state.openScreen);
  const { data = [] } = useQuery(accountsQuery);
  return (
    <Part section="accounts" more={() => openScreen('diagnostics')} empty={null}>
      {data.map((info) => (
        <li key={info.account.id} className="py-1.5 pl-4">
          <span className="block truncate font-medium">{info.account.name}</span>
          <StatusLine info={info} />
        </li>
      ))}
    </Part>
  );
}

const EVERY_KIND = { kinds: [], accountId: null, person: '', since: null };

function ActivityPart() {
  const openScreen = useNavigation((state) => state.openScreen);
  const { data: accounts = [] } = useQuery(accountsQuery);
  const { data, error } = useInfiniteQuery(timelineQuery(EVERY_KIND, 20));
  const now = useNow();
  // What lies ahead has sections of its own.
  const past = data?.pages[0]?.filter((entry) => entry.at <= now).slice(0, 6);
  return (
    <Part
      section="activity"
      more={() => openScreen('timeline')}
      empty={error ? error.message : past?.length === 0 ? 'Nothing has happened yet.' : null}
      pending={!past}
    >
      {past?.map((entry) => (
        <TimelineRow key={entry.key} entry={entry} accounts={accounts} />
      ))}
    </Part>
  );
}

const CONTENT: Record<HomeSection, ComponentType> = {
  priority: () => (
    <Messages
      section="priority"
      view={{ kind: 'priority' }}
      filter="unread"
      empty="No important message is unread."
    />
  ),
  needsReply: () => (
    <Waiting section="needsReply" kind="respond" empty="Nobody is waiting for you." />
  ),
  followUps: () => (
    <Waiting section="followUps" kind="reply" empty="You are not waiting for an answer." />
  ),
  recent: () => <Messages section="recent" view={INBOX} empty="Your inboxes are empty." />,
  scheduled: Scheduled,
  snoozed: () => (
    <Messages
      section="snoozed"
      view={{ kind: 'snoozed' }}
      empty="Nothing is snoozed."
      when="snoozed"
    />
  ),
  drafts: Drafts,
  traffic: Traffic,
  categories: Categories,
  senders: Senders,
  accounts: Accounts,
  activity: ActivityPart,
};

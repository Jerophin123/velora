import { useQuery } from '@tanstack/react-query';
import { INBOX, useNavigation } from '@/app/router/navigation';
import { useFollowUps } from '@/features/followUps/useFollowUps';
import { useNow } from '@/hooks/useNow';
import { draftsQuery, mailboxesQuery, priorityUnreadQuery } from '@/lib/api/mail';

interface Tile {
  label: string;
  /** Undefined while it is being counted. */
  value: number | undefined;
  note: string;
  /** Needs attention, which the note says in words. */
  alarming?: boolean;
  open: () => void;
}

/** The numbers of the moment. Each one leads to what it counts. */
export function Tiles() {
  const { openScreen, openView, setFilter } = useNavigation.getState();
  const { data: mailboxes } = useQuery(mailboxesQuery);
  const { data: priority } = useQuery(priorityUnreadQuery);
  const { data: drafts } = useQuery(draftsQuery);
  const { open } = useFollowUps();
  const now = useNow();

  const inboxes = mailboxes?.filter(({ role }) => role === 'inbox');
  const sum = (key: 'unread' | 'total') => inboxes?.reduce((all, box) => all + box[key], 0);
  const ofKind = (kind: 'respond' | 'reply') => open.filter((one) => one.kind === kind);
  const overdue = (list: typeof open) => list.filter(({ dueAt }) => dueAt <= now).length;
  const due = (list: typeof open) =>
    overdue(list) > 0 ? `${overdue(list)} due` : list.length > 0 ? 'None due yet' : 'No reminders';
  const scheduled = drafts?.filter(({ state, sendAt }) => state === 'queued' && sendAt !== null);
  const failed = drafts?.filter(({ state }) => state === 'failed' || state === 'uncertain').length;
  const unfinished = drafts?.filter(({ state }) => state === 'editing').length;
  const waiting = ofKind('respond');
  const asked = ofKind('reply');

  const tiles: Tile[] = [
    {
      label: 'Unread',
      value: sum('unread'),
      note: `of ${(sum('total') ?? 0).toLocaleString()} in inboxes`,
      open: () => {
        openView(INBOX);
        setFilter('unread');
      },
    },
    {
      label: 'Important',
      value: priority,
      note: 'and unread',
      open: () => openView({ kind: 'priority' }),
    },
    {
      label: 'To answer',
      value: waiting.length,
      note: due(waiting),
      alarming: overdue(waiting) > 0,
      open: () => openScreen('followUps'),
    },
    {
      label: 'Awaiting reply',
      value: asked.length,
      note: due(asked),
      alarming: overdue(asked) > 0,
      open: () => openScreen('followUps'),
    },
    {
      label: 'Scheduled',
      value: scheduled?.length,
      note: 'to be sent later',
      open: () => openScreen('scheduled'),
    },
    {
      label: 'Drafts',
      value: unfinished === undefined ? undefined : unfinished + (failed ?? 0),
      note: failed ? `${failed} not sent` : 'unfinished',
      alarming: Boolean(failed),
      open: () => openScreen('drafts'),
    },
  ];
  return (
    <div className="@container mb-4">
      <ul
        aria-label="At a glance"
        className="grid grid-cols-2 gap-3 @min-[480px]:grid-cols-3 @min-[900px]:grid-cols-6"
      >
        {tiles.map((tile) => (
          <li key={tile.label}>
            <button
              type="button"
              onClick={tile.open}
              className="flex h-full w-full flex-col rounded-panel border border-line px-4 py-4 text-left transition duration-150 hover:border-line-strong hover:bg-hover"
            >
              <span className="text-ink-soft">{tile.label}</span>
              <span className="mt-1 text-headline font-semibold">
                {tile.value?.toLocaleString() ?? '–'}
              </span>
              <span
                className={`text-small ${tile.alarming ? 'font-medium text-danger' : 'text-ink-faint'}`}
              >
                {tile.note}
              </span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}

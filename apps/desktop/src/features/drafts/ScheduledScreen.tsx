import { useQuery, useQueryClient } from '@tanstack/react-query';
import { CalendarClock, Info } from 'lucide-react';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorState } from '@/components/feedback/ErrorState';
import { WaitingPage } from '@/components/feedback/Handoff';
import { Page } from '@/components/layout/Page';
import { Banner, TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { MenuButton } from '@/components/ui/MenuButton';
import { TimeMenu } from '@/components/ui/TimeMenu';
import { useCompose } from '@/features/compose/composeStore';
import { useSettings, useUpdateSettings } from '@/features/settings/useSettings';
import { attempt } from '@/lib/api/attempt';
import { draftsQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { people, whenTime } from '@/lib/utilities/format';
import { useToasts } from '@/stores/toasts';
import type { Draft } from '@/types/generated/Draft';

/** Messages with a time to leave. They wait on this computer, so it has to be on. */
export function ScheduledScreen() {
  const { keepRunning } = useSettings();
  const update = useUpdateSettings();
  const { data, error, refetch } = useQuery(draftsQuery);
  if (error) {
    return (
      <div className="m-auto p-8">
        <ErrorState
          title="Scheduled messages could not be read"
          message={error.message}
          onRetry={() => void refetch()}
        />
      </div>
    );
  }
  if (!data) return <WaitingPage title="Scheduled" />;
  const waiting = data
    .filter((draft) => draft.state === 'queued' && draft.sendAt !== null)
    .toSorted((a, b) => (a.sendAt ?? 0) - (b.sendAt ?? 0));
  return (
    <Page title="Scheduled">
      <div className="mb-6">
        <Banner
          icon={Info}
          actions={
            !keepRunning && (
              <TextButton onClick={() => update({ keepRunning: true })}>
                Keep running in the tray
              </TextButton>
            )
          }
        >
          These messages wait on this computer. They leave at their time only if it is on, connected
          and VELORA is running. Otherwise they leave as soon as that is so again.
          {keepRunning && ' VELORA keeps running when you close its window.'}
        </Banner>
      </div>
      {waiting.length === 0 ? (
        <EmptyState icon={CalendarClock} title="Nothing scheduled">
          Choose a time beside the Send button while you write.
        </EmptyState>
      ) : (
        <ul className="divide-y divide-line border-y border-line">
          {waiting.map((draft) => (
            <Entry key={draft.id} draft={draft} />
          ))}
        </ul>
      )}
    </Page>
  );
}

function Entry({ draft }: { draft: Draft }) {
  const client = useQueryClient();
  const openDraft = useCompose((state) => state.openDraft);
  const { id, content } = draft;
  const takeBack = async () => {
    const back = await attempt(call('draft_unsend', { id }));
    await refresh(client, 'drafts');
    return back !== undefined;
  };
  const move = async (sendAt: number | null) => {
    if (!(await takeBack())) return;
    const sent = await attempt(call('draft_send', { id, sendAt }));
    await refresh(client, 'drafts');
    if (sent === undefined) return;
    const { show } = useToasts.getState();
    show(sendAt ? `Will be sent ${whenTime(new Date(sendAt))}.` : 'Sending…');
  };
  return (
    <li className="flex flex-wrap items-center gap-x-4 gap-y-2 py-3">
      <div className="min-w-[220px] flex-1">
        <p className="truncate font-medium">{content.subject || 'No subject'}</p>
        <p className="truncate text-small text-ink-soft">To {people(content.to)}</p>
        <p className="text-small text-accent">{whenTime(new Date(draft.sendAt ?? 0))}</p>
        {draft.error && <p className="text-small text-danger">{draft.error}</p>}
      </div>
      <div className="flex items-center gap-1">
        <Button onClick={() => void takeBack().then((back) => back && openDraft(id))}>Edit</Button>
        <Button variant="ghost" onClick={() => void move(null)}>
          Send now
        </Button>
        <MenuButton icon={CalendarClock} label="Another time">
          {(close) => (
            <TimeMenu
              action="Move"
              onChoose={(at) => {
                close();
                void move(at);
              }}
            />
          )}
        </MenuButton>
        <Button
          variant="ghost"
          onClick={() =>
            void takeBack().then(
              (back) => back && useToasts.getState().show('Not scheduled. It is a draft again.'),
            )
          }
        >
          Cancel
        </Button>
      </div>
    </li>
  );
}

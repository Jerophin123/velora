import { AlarmClock, Check, Reply, Trash2, X } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorState } from '@/components/feedback/ErrorState';
import { WaitingPage } from '@/components/feedback/Handoff';
import { Page } from '@/components/layout/Page';
import { TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import { IconButton } from '@/components/ui/IconButton';
import { MenuButton } from '@/components/ui/MenuButton';
import { TextArea } from '@/components/ui/TextField';
import { TimeMenu } from '@/components/ui/TimeMenu';
import { useCompose } from '@/features/compose/composeStore';
import { MessageLine } from '@/features/mail/MessageLine';
import { useActions, type Actions } from '@/features/mail/useActions';
import { useNow } from '@/hooks/useNow';
import { people, shortTime, whenTime } from '@/lib/utilities/format';
import { followUpChoices } from '@/lib/utilities/times';
import type { FollowUp } from '@/types/generated/FollowUp';
import { dueLabel, useFollowUps, type FollowUpActions } from './useFollowUps';

const GROUPS = [
  { kind: 'reply', title: 'Waiting for others', empty: 'You are not waiting for an answer.' },
  { kind: 'respond', title: 'Waiting for you', empty: 'Nobody is waiting for you.' },
] as const;

export function FollowUpsScreen() {
  const followUps = useFollowUps();
  const actions = useActions();
  const { list, open, resolved, suggestions } = followUps;
  if (list.error) {
    return (
      <div className="m-auto p-8">
        <ErrorState
          title="Follow-ups could not be read"
          message={list.error.message}
          onRetry={() => void list.refetch()}
        />
      </div>
    );
  }
  if (!list.data) return <WaitingPage title="Follow-ups" />;
  return (
    <Page
      title="Follow-ups"
      intro="Reminders that you set for answers. An answer in the conversation completes them."
    >
      {open.length + resolved.length + suggestions.length === 0 && (
        <EmptyState icon={Reply} title="No follow-ups">
          Choose “Remind me” on a message, or while you write one.
        </EmptyState>
      )}
      {open.length > 0 &&
        GROUPS.map(({ kind, title, empty }) => {
          const entries = open.filter((followUp) => followUp.kind === kind);
          return (
            <Group key={kind} title={title}>
              {entries.length === 0 ? (
                <p className="py-3 text-ink-faint">{empty}</p>
              ) : (
                <ul className="divide-y divide-line">
                  {entries.map((followUp) => (
                    <Entry
                      key={followUp.id}
                      followUp={followUp}
                      followUps={followUps}
                      actions={actions}
                    />
                  ))}
                </ul>
              )}
            </Group>
          );
        })}
      {suggestions.length > 0 && (
        <Group title="Perhaps">
          <p className="pt-2 pb-1 text-small text-ink-faint">
            Conversations that stopped at a question. Nothing is set until you choose it.
          </p>
          <ul className="divide-y divide-line">
            {suggestions.map((suggestion) => (
              <Suggestion
                key={suggestion.message.id + suggestion.kind}
                suggestion={suggestion}
                followUps={followUps}
                actions={actions}
              />
            ))}
          </ul>
        </Group>
      )}
      {resolved.length > 0 && (
        <details>
          <summary className="mb-2 w-fit rounded-control font-semibold">
            Completed ({resolved.length})
          </summary>
          <ul className="divide-y divide-line border-y border-line">
            {resolved.map((followUp) => (
              <li key={followUp.id} className="flex items-center gap-3 py-2">
                <button
                  type="button"
                  onClick={() => void actions.showId(followUp.messageId)}
                  className="min-w-0 flex-1 truncate rounded-control text-left"
                >
                  {followUp.subject || 'No subject'}
                  <span className="text-ink-faint"> · {people(followUp.people)}</span>
                </button>
                <span className="shrink-0 text-small text-ink-faint">
                  {followUp.state === 'answered' ? 'Answered' : 'Done'}{' '}
                  {followUp.resolvedAt && shortTime(new Date(followUp.resolvedAt), new Date())}
                </span>
                <TextButton onClick={() => void followUps.reopen(followUp)}>Open again</TextButton>
              </li>
            ))}
          </ul>
        </details>
      )}
    </Page>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mb-9">
      <h2 className="border-b border-line-strong pb-2 font-semibold">{title}</h2>
      {children}
    </section>
  );
}

interface EntryProps {
  followUp: FollowUp;
  followUps: FollowUpActions;
  actions: Actions;
}

function Entry({ followUp, followUps, actions }: EntryProps) {
  const now = useNow();
  const start = useCompose((state) => state.start);
  const [editing, setEditing] = useState(false);
  const due = dueLabel(followUp.dueAt, now);
  const waiting = followUp.kind === 'reply';
  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 py-2.5">
      <button
        type="button"
        onClick={() => void actions.showId(followUp.messageId)}
        className="min-w-[220px] flex-1 rounded-control text-left"
      >
        <span className="flex items-baseline gap-2">
          <span className="truncate font-medium">{followUp.subject || 'No subject'}</span>
          <span
            title={whenTime(new Date(followUp.dueAt))}
            className={`ml-auto shrink-0 text-small ${due.overdue ? 'font-medium text-danger' : 'text-accent'}`}
          >
            {due.text}
          </span>
        </span>
        <span className="block truncate text-small text-ink-soft">
          {waiting ? 'You wrote to ' : 'From '}
          {people(followUp.people) || 'nobody'},{' '}
          {shortTime(new Date(followUp.messageAt), new Date())}
        </span>
        {followUp.note && (
          <span className="block text-small text-pretty text-ink-faint">{followUp.note}</span>
        )}
      </button>
      <span className="flex items-center">
        <IconButton
          icon={Check}
          label="Mark as done"
          onClick={() => void followUps.resolve(followUp)}
        />
        <IconButton
          icon={Reply}
          label={waiting ? 'Write again' : 'Reply'}
          onClick={() =>
            void actions
              .showId(followUp.messageId)
              .then(() => start(waiting ? 'replyAll' : 'reply', followUp.messageId))
          }
        />
        <MenuButton icon={AlarmClock} label="Another time">
          {(close) => (
            <TimeMenu
              action="Move"
              choices={followUpChoices(new Date(now))}
              onChoose={(at) => {
                close();
                void followUps.reschedule(followUp, at);
              }}
            />
          )}
        </MenuButton>
        <IconButton
          icon={Trash2}
          label="Remove the reminder"
          onClick={() => void followUps.remove(followUp)}
        />
        <TextButton onClick={() => setEditing(true)}>
          {followUp.note ? 'Edit note' : 'Add note'}
        </TextButton>
      </span>
      {editing && (
        <NoteDialog
          note={followUp.note}
          onClose={() => setEditing(false)}
          onSave={(note) => followUps.note(followUp, note)}
        />
      )}
    </li>
  );
}

interface NoteDialogProps {
  note: string;
  onSave: (note: string) => Promise<boolean>;
  onClose: () => void;
}

function NoteDialog({ note, onSave, onClose }: NoteDialogProps) {
  const [text, setText] = useState(note);
  return (
    <Dialog title="Note" onClose={onClose}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          void onSave(text).then((saved) => saved && onClose());
        }}
      >
        <TextArea
          label="Only you see this"
          autoFocus
          maxLength={500}
          value={text}
          onChange={(event) => setText(event.target.value)}
        />
        <div className="mt-4 flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" variant="primary">
            Save
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

interface SuggestionProps {
  suggestion: FollowUpActions['suggestions'][number];
  followUps: FollowUpActions;
  actions: Actions;
}

/** A proposal. It becomes a reminder only when the person picks a time. */
export function Suggestion({ suggestion, followUps, actions }: SuggestionProps) {
  const { message, reason } = suggestion;
  const [now] = useState(() => new Date());
  return (
    <MessageLine
      message={message}
      actions={actions}
      onOpen={() => void actions.showId(message.id)}
      note={reason}
    >
      <MenuButton icon={AlarmClock} label="Remind me">
        {(close) => (
          <TimeMenu
            action="Remind me"
            choices={followUpChoices(now)}
            onChoose={(at) => {
              close();
              void actions.remind([message], at);
            }}
          />
        )}
      </MenuButton>
      <IconButton icon={X} label="Not needed" onClick={() => void followUps.dismiss(suggestion)} />
    </MessageLine>
  );
}

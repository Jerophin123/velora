import { useQuery, useQueryClient } from '@tanstack/react-query';
import { FileText, Paperclip } from 'lucide-react';
import { useState } from 'react';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorState } from '@/components/feedback/ErrorState';
import { WaitingPage } from '@/components/feedback/Handoff';
import { Page } from '@/components/layout/Page';
import { Button } from '@/components/ui/Button';
import { Confirm } from '@/components/ui/Confirm';
import { useCompose } from '@/features/compose/composeStore';
import { attempt } from '@/lib/api/attempt';
import { draftsQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { people, shortTime, whenTime } from '@/lib/utilities/format';
import type { Draft } from '@/types/generated/Draft';

/** Messages that have not left this computer: the outbox first, then drafts. */
export function DraftsScreen() {
  const { data, error, refetch } = useQuery(draftsQuery);
  if (error) {
    return (
      <div className="m-auto p-8">
        <ErrorState
          title="Drafts could not be read"
          message={error.message}
          onRetry={() => void refetch()}
        />
      </div>
    );
  }
  if (!data) return <WaitingPage title="Drafts" />;
  const outbox = data.filter((draft) => draft.state !== 'editing');
  const drafts = data.filter((draft) => draft.state === 'editing');
  return (
    <Page title="Drafts">
      {data.length === 0 && (
        <EmptyState icon={FileText} title="No drafts">
          What you write is saved here until you send it.
        </EmptyState>
      )}
      {outbox.length > 0 && <List title="Outbox" drafts={outbox} />}
      {drafts.length > 0 && <List title="Not sent yet" drafts={drafts} />}
      {data.length > 0 && (
        <p className="text-small text-ink-faint">
          Drafts are stored on this computer only. Other devices do not show them.
        </p>
      )}
    </Page>
  );
}

function List({ title, drafts }: { title: string; drafts: Draft[] }) {
  return (
    <section className="mb-9">
      <h2 className="border-b border-line-strong pb-2 font-semibold">{title}</h2>
      <ul className="divide-y divide-line">
        {drafts.map((draft) => (
          <Entry key={draft.id} draft={draft} />
        ))}
      </ul>
    </section>
  );
}

function Entry({ draft }: { draft: Draft }) {
  const client = useQueryClient();
  const openDraft = useCompose((state) => state.openDraft);
  const [deleting, setDeleting] = useState(false);
  const { state, content, id } = draft;
  const then = async (work: Promise<unknown>) => {
    const done = (await attempt(work)) !== undefined;
    await refresh(client, 'drafts');
    return done;
  };
  const takeBack = async () => {
    if (await then(call('draft_unsend', { id }))) openDraft(id);
  };
  const text = content.text.replaceAll('\n', ' ').trim();

  return (
    <li className="flex flex-wrap items-center gap-x-4 gap-y-2 py-3">
      <button
        type="button"
        disabled={state === 'sending'}
        onClick={() => (state === 'queued' ? void takeBack() : openDraft(id))}
        className="min-w-[200px] flex-1 rounded-control text-left"
      >
        <span className="flex items-baseline gap-2">
          <span className="truncate font-medium">{content.subject || 'No subject'}</span>
          {draft.attachments.length > 0 && (
            <Paperclip size={12} className="shrink-0" aria-label="Has attachments" />
          )}
          <span className="ml-auto shrink-0 text-small text-ink-faint">
            {shortTime(new Date(draft.updatedAt), new Date())}
          </span>
        </span>
        <span className="block truncate text-small text-ink-soft">
          {content.to.length > 0 ? `To ${people(content.to)}` : 'No recipients yet'}
        </span>
        {text && <span className="block truncate text-small text-ink-faint">{text}</span>}
        <Status draft={draft} />
      </button>
      <span className="flex gap-2">
        {state === 'queued' && <Button onClick={() => void takeBack()}>Edit</Button>}
        {(state === 'failed' || state === 'uncertain') && (
          <Button onClick={() => void then(call('draft_send', { id, sendAt: null }))}>
            Send again
          </Button>
        )}
        {state !== 'sending' && (
          <Button variant="ghost" onClick={() => setDeleting(true)}>
            Delete
          </Button>
        )}
      </span>
      {deleting && (
        <Confirm
          title="Delete this draft?"
          action="Delete"
          onClose={() => setDeleting(false)}
          onConfirm={() => then(call('draft_delete', { id }))}
        >
          “{content.subject || 'No subject'}” will not be sent. This cannot be undone.
        </Confirm>
      )}
    </li>
  );
}

function Status({ draft }: { draft: Draft }) {
  const [now] = useState(() => Date.now());
  const style = 'mt-1 block text-small';
  switch (draft.state) {
    case 'editing':
      return null;
    case 'sending':
      return <span className={`${style} text-accent`}>Sending now…</span>;
    case 'queued':
      return (
        <span className={`${style} text-accent`}>
          {draft.sendAt && draft.sendAt > now
            ? `Will be sent ${whenTime(new Date(draft.sendAt))}, if VELORA is running.`
            : `Waiting to be sent. ${draft.error ?? ''}`}
        </span>
      );
    case 'failed':
      return <span className={`${style} text-danger`}>Not sent. {draft.error}</span>;
    case 'uncertain':
      return (
        <span className={`${style} text-danger`}>
          The connection broke while this was being sent, so it may have arrived. Check your sent
          mail before you send it again.
        </span>
      );
  }
}

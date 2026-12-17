import type { QueryClient } from '@tanstack/react-query';
import { create } from 'zustand';
import { looksValid } from '@/features/compose/addresses';
import { useCompose } from '@/features/compose/composeStore';
import { sendDraft } from '@/features/compose/send';
import { call } from '@/lib/tauri/bridge';
import { whenTime } from '@/lib/utilities/format';
import { useToasts } from '@/stores/toasts';
import { useChat, type Proposal } from './chatStore';

interface Permission {
  account: string;
  identity: string;
  address: string;
  sender: string;
  text: string;
  since: number;
  until: number;
}
export const useAutoReply = create<{ permission: Permission | null }>(() => ({ permission: null }));
export function cancelAutoReply() {
  useAutoReply.setState({ permission: null });
}

export async function offerAutoReply(
  source: string,
  text: string,
  until: number,
): Promise<Proposal> {
  const { detail } = await call('message_open', { id: source });
  const accounts = await call('accounts_list');
  const account = accounts.find((a) => a.account.id === detail.accountId);
  const own = accounts.flatMap((a) => a.identities);
  const identity = account?.identities.find(
    (i) => i.email.toLowerCase() === account.account.email.toLowerCase(),
  );
  const sender = detail.from.email.toLowerCase();
  if (
    !identity ||
    !looksValid(sender) ||
    own.some((i) => i.email.toLowerCase() === sender) ||
    /^(no-?reply|mailer-daemon|postmaster)@/i.test(sender)
  )
    throw new Error('Choose a message from another person.');
  if (!text.trim() || text.length > 4000)
    throw new Error('Enter a reply of up to 4,000 characters.');
  if (until <= Date.now() || until > Date.now() + 86400000)
    throw new Error('Choose an expiry within the next 24 hours.');
  return {
    title: 'Allow one automatic reply?',
    button: 'Allow once',
    facts: [
      ['From', identity.email],
      ['To', sender],
      ['Until', whenTime(new Date(until))],
    ],
    text,
    warning:
      'This sends the exact text above without another prompt on the next direct email from this address. Sender addresses can be forged. Quitting VELORA cancels permission.',
    carryOut: async () => {
      const settings = await call('settings_get');
      if (settings.assistant === 'off') throw new Error('The assistant is off.');
      if (useAutoReply.getState().permission)
        throw new Error('Cancel the existing automatic reply first.');
      if (Date.now() >= until) throw new Error('This permission has expired.');
      const permission = {
        account: detail.accountId,
        identity: identity.id,
        address: identity.email.toLowerCase(),
        sender,
        text,
        since: Date.now(),
        until,
      };
      useAutoReply.setState({ permission });
      setTimeout(() => {
        if (useAutoReply.getState().permission === permission) cancelAutoReply();
      }, until - Date.now());
      return { note: 'One automatic reply enabled for ' + sender + '.' };
    },
  };
}

const current = (p: Permission) => useAutoReply.getState().permission === p && Date.now() < p.until;
function report(text: string, failed = false) {
  useChat.getState().add({ kind: failed ? 'problem' : 'did', text });
  useToasts.getState().show(text);
}

/** Only new, deduplicated arrivals. No incoming content is given to a model. */
let queue = Promise.resolve();
export function onArrival(client: QueryClient, ids: string[]) {
  const p = useAutoReply.getState().permission;
  if (!p) return Promise.resolve();
  queue = queue.then(() => processArrival(client, ids, p));
  return queue;
}
async function processArrival(client: QueryClient, ids: string[], p: Permission) {
  for (const id of ids) {
    if (!current(p)) return;
    try {
      let { detail: m } = await call('message_open', { id });
      if (m.accountId !== p.account || m.from.email.toLowerCase() !== p.sender) continue;
      if (m.body === 'missing') {
        await call('message_fetch', { id });
        m = (await call('message_open', { id })).detail;
      }
      if (
        m.body !== 'present' ||
        m.accountId !== p.account ||
        m.from.email.toLowerCase() !== p.sender ||
        m.receivedAt < Math.floor(p.since / 1000) * 1000 ||
        m.receivedAt > Date.now() + 60000 ||
        m.answered ||
        m.to.length !== 1 ||
        m.to[0]?.email.toLowerCase() !== p.address ||
        m.cc.length ||
        m.bcc.length ||
        m.crypto ||
        m.unsubscribes ||
        m.replyTo.some((a) => a.email.toLowerCase() !== p.sender)
      )
        continue;

      const headers = await call('message_headers', { id });
      if (
        !headers.trim() ||
        /^(auto-submitted|precedence|list-[^:]+|x-auto-response-suppress|x-autoreply|x-autorespond)\s*:|^return-path:\s*<>/im.test(
          headers,
        )
      )
        continue;
      const settings = await call('settings_get');
      if (!current(p) || settings.assistant === 'off') return;
      const accounts = await call('accounts_list');
      if (
        !current(p) ||
        !accounts.some(
          (a) =>
            a.account.id === p.account &&
            a.identities.some((i) => i.id === p.identity && i.email.toLowerCase() === p.address),
        )
      )
        return;
      const draft = await call('draft_create', {
        kind: 'reply',
        source: id,
        account: p.account,
        when: '',
      });
      const { content } = draft;
      if (
        !current(p) ||
        draft.accountId !== p.account ||
        draft.sourceId !== id ||
        content.identityId !== p.identity ||
        content.to.length !== 1 ||
        content.to[0]?.email.toLowerCase() !== p.sender ||
        content.cc.length ||
        content.bcc.length ||
        draft.attachments.length
      ) {
        await call('draft_delete', { id: draft.id });
        continue;
      }
      const saved = await call('draft_save', {
        id: draft.id,
        content: { ...content, html: '', text: p.text },
      });
      const checked = await call('draft_get', { id: draft.id });
      if (
        !current(p) ||
        checked.updatedAt !== saved.updatedAt ||
        checked.attachments.length ||
        JSON.stringify(checked.content) !== JSON.stringify(saved.content) ||
        useCompose.getState().openIds.includes(draft.id)
      ) {
        if (current(p)) cancelAutoReply();
        report('Automatic reply stopped. Review the draft before sending.', true);
        return;
      }
      // Consume before dispatch, including on an ambiguous failure. Concurrent arrivals cannot reuse it.
      cancelAutoReply();
      await sendDraft(client, draft.id, null, Math.max(10, settings.undoSendSeconds));
      report('Automatic reply queued for ' + p.sender + '.');
      return;
    } catch {
      if (useAutoReply.getState().permission === p) cancelAutoReply();
      report('Automatic reply stopped. Check Drafts and Scheduled before sending again.', true);
      return;
    }
  }
}

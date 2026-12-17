import type { QueryClient } from '@tanstack/react-query';
import { looksValid, parseAddresses } from '@/features/compose/addresses';
import { createDraft, useCompose } from '@/features/compose/composeStore';
import { sendDraft } from '@/features/compose/send';
import { replaceSignature, toParagraphs, toText } from '@/features/compose/text';
import { refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { whenTime } from '@/lib/utilities/format';
import type { Address } from '@/types/generated/Address';
import type { ComposeKind } from '@/types/generated/ComposeKind';
import type { DraftContent } from '@/types/generated/DraftContent';
import type { Identity } from '@/types/generated/Identity';
import type { MessageSummary } from '@/types/generated/MessageSummary';
import type { Proposal } from './chatStore';
import { Problem } from './names';

/** A message as the assistant describes it. */
export interface Writing {
  to?: string[] | null | undefined;
  cc?: string[] | null | undefined;
  bcc?: string[] | null | undefined;
  subject?: string | null | undefined;
  text: string;
  /** One of the person's own addresses. */
  from?: string | null | undefined;
}

export const full = ({ name, email }: Address) => (name ? `${name} <${email}>` : email);

/** Addresses the assistant wrote. A name alone is not one, and is never guessed at. */
function recipients(written: string[] | null | undefined): Address[] {
  const found = (written ?? []).flatMap(parseAddresses);
  const wrong = found.find(({ email }) => !looksValid(email));
  if (wrong) throw new Problem(`“${wrong.email}” is not an address. Use find_people, or ask.`);
  return found;
}

/** Turns a description into what a new draft is filled with, or says what is wrong with it. */
export async function filling(writing: Writing) {
  const [to, cc, bcc] = [writing.to, writing.cc, writing.bcc].map(recipients);
  const accounts = await call('accounts_list');
  const identities = accounts.flatMap((info) => info.identities);
  let sender: Identity | undefined;
  if (writing.from) {
    const wanted = parseAddresses(writing.from)[0]?.email.toLowerCase();
    sender = identities.find(({ email }) => email.toLowerCase() === wanted);
    if (!sender) {
      const own = identities.map(({ email }) => email).join(', ');
      throw new Problem(`“${writing.from}” is not one of the person's own addresses: ${own}`);
    }
  }
  const fill = (content: DraftContent): Partial<DraftContent> => {
    const before = identities.find(({ id }) => id === content.identityId)?.signature ?? '';
    const below = sender ? replaceSignature(content.html, before, sender.signature) : content.html;
    return {
      ...(sender && { identityId: sender.id }),
      ...(to?.length && { to }),
      ...(cc?.length && { cc }),
      ...(bcc?.length && { bcc }),
      ...(writing.subject && { subject: writing.subject }),
      html: toParagraphs(writing.text) + below,
    };
  };
  return { fill, identities };
}

/** Addresses without any earlier mail or contact, which a person should look at twice. */
async function strangers(all: Address[]): Promise<string[]> {
  const unknown = await Promise.all(
    all.map(async ({ email }) => {
      const found = await call('people_list', { search: email });
      const same = (other: string) => other.toLowerCase() === email.toLowerCase();
      return found.some((person) => same(person.address.email)) ? [] : [email];
    }),
  );
  return unknown.flat();
}

interface Sending extends Writing {
  kind: ComposeKind;
  source?: MessageSummary;
  /** Sent later when it is a moment. */
  moment: number | null;
}

/**
 * Prepares a message as a real draft, so that the card shows exactly what would be sent. Sending
 * takes the person's click and then goes the same way as from the editor.
 */
export async function propose(client: QueryClient, sending: Sending): Promise<Proposal> {
  const { kind, source, moment } = sending;
  const { fill, identities } = await filling(sending);
  const { undoSendSeconds } = await call('settings_get');
  const draft = await createDraft(kind, source?.id ?? null, fill);
  const { id, content } = draft;
  await refresh(client, 'drafts');

  const from = identities.find((identity) => identity.id === content.identityId);
  const unknown = await strangers([...content.to, ...content.cc, ...content.bcc]);
  const facts: [string, string][] = [
    ['From', from ? full(from) : ''],
    ['To', content.to.map(full).join(', ')],
    ['Cc', content.cc.map(full).join(', ')],
    ['Bcc', content.bcc.map(full).join(', ')],
    ['Subject', content.subject],
    ['When', moment ? whenTime(new Date(moment)) : ''],
    ['Files', draft.attachments.map(({ name }) => name).join(', ')],
  ];
  return {
    title: moment ? 'Send this message later' : 'Send this message',
    button: moment ? 'Schedule' : 'Send',
    facts: facts.filter(([, value]) => value !== ''),
    text: content.html ? toText(content.html) : content.text,
    ...(unknown.length > 0 && {
      warning: `You have no earlier mail with ${unknown.join(', ')}. Check the address.`,
    }),
    carryOut: async () => {
      const now = await call('draft_get', { id });
      // What is sent has to be what the card shows.
      if (now.updatedAt !== draft.updatedAt || useCompose.getState().openIds.includes(id)) {
        throw new Error('This draft was opened or changed meanwhile. Send it from the editor.');
      }
      await sendDraft(client, id, moment, undoSendSeconds);
      return moment
        ? { note: `Scheduled for ${whenTime(new Date(moment))}, if VELORA is running then.` }
        : {
            note: 'Handed over for sending.',
            data: 'The person agreed. It is on its way, and VELORA says when it was sent or failed.',
          };
    },
    refuse: async () => {
      await call('draft_delete', { id });
      await refresh(client, 'drafts');
    },
    edit: () => useCompose.getState().openDraft(id),
  };
}

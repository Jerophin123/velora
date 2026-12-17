import { z } from 'zod';
import { INBOX, useNavigation, type SettingsSection } from '@/app/router/navigation';
import { openPlace, PLACES } from '@/app/router/places';
import { statusOf } from '@/features/accounts/status';
import { useCompose } from '@/features/compose/composeStore';
import { CATEGORIES, categoryLabel } from '@/features/mail/categories';
import { refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { people, whenTime } from '@/lib/utilities/format';
import { localDates } from '@/lib/utilities/search';
import type { MailView } from '@/types/generated/MailView';
import type { MessageSummary } from '@/types/generated/MessageSummary';
import { ability, list, saveSettings, text, two, type Ability } from './ability';
import { messageNamed, nameDraft, nameMessage, Problem } from './names';
import { filling, full } from './writing';

const SETTINGS: readonly SettingsSection[] = [
  'accounts',
  'general',
  'workspace',
  'notifications',
  'shortcuts',
  'labels',
  'assistant',
  'security',
  'storage',
  'legal',
  'about',
];

const VIEWS = {
  all: { kind: 'everything', accountId: null },
  inbox: INBOX,
  priority: { kind: 'priority' },
  starred: { kind: 'starred' },
  snoozed: { kind: 'snoozed' },
  sent: { kind: 'unified', role: 'sent' },
  archive: { kind: 'unified', role: 'archive' },
  spam: { kind: 'unified', role: 'junk' },
  trash: { kind: 'unified', role: 'trash' },
} as const satisfies Record<string, MailView>;
const VIEW_NAMES = Object.keys(VIEWS) as (keyof typeof VIEWS)[];

const stamp = (ms: number) => {
  const at = new Date(ms);
  return `${at.getFullYear()}-${two(at.getMonth() + 1)}-${two(at.getDate())} ${two(at.getHours())}:${two(at.getMinutes())}`;
};
const subjectOf = ({ subject }: { subject: string }) => subject || 'No subject';

/** One message in a line. The preview is short, so that a list stays cheap to read. */
function lineOf(message: MessageSummary): string {
  const marks = [
    !message.read && 'unread',
    message.starred && 'starred',
    message.priority && 'important',
    message.answered && 'answered',
    message.hasAttachments && 'has files',
    message.category && categoryLabel(message.category),
  ];
  return [
    nameMessage(message),
    stamp(message.receivedAt),
    `from ${full(message.from)}`,
    `to ${message.to.slice(0, 3).map(full).join(', ')}`,
    `subject: ${subjectOf(message)}`,
    marks.filter(Boolean).join(', '),
    message.preview.slice(0, 140),
  ].join(' | ');
}

const summary = async (id: string) => (await call('message_open', { id })).detail;

/** What only looks at mail or changes what is on the screen. These need no question. */
export const LOOKING: Record<string, Ability> = {
  find_mail: ability({
    what: 'Finds stored messages, the newest first. The query takes words and the operators from: to: subject: is:unread is:read is:starred is:priority has:attachment filename: label: category: after:2026-01-31 before:2026-02-28 on:today after:7d. Quote a value with spaces, such as from:"Ann Lee".',
    takes: `{"query"?: text, "place"?: ${VIEW_NAMES.join('|')}, "limit"?: 1-30}`,
    schema: z.object({
      query: text.nullish(),
      place: z.enum(VIEW_NAMES).nullish(),
      limit: z.number().nullish(),
    }),
    run: async ({ query, place, limit }) => {
      const request = {
        view: VIEWS[place ?? 'all'],
        filter: 'all',
        query: localDates(query ?? '', new Date()),
        after: null,
        limit: Math.min(Math.max(Math.round(limit ?? 15), 1), 30),
      } as const;
      const { messages, next } = await call('messages_list', { request });
      const where = [query && ` “${query}”`, place && ` in ${place}`].filter(Boolean).join('');
      const lines = messages.map(lineOf).join('\n') || 'Nothing found.';
      return {
        note: `Looked for mail${where}: ${messages.length}${next ? ' or more' : ''} found`,
        data: next ? `${lines}\nThere are more.` : lines,
      };
    },
  }),
  read_mail: ability({
    what: 'Gives the text of a message with its whole conversation.',
    takes: '{"message": "m1"}',
    schema: z.object({ message: text }),
    run: async ({ message }) => {
      const found = messageNamed(message);
      const data = await call('assistant_read', { id: found.id });
      return { note: `Read “${subjectOf(found)}”`, data };
    },
  }),
  overview: ability({
    what: 'Counts what needs attention: unread mail, follow-ups, drafts, scheduled messages and the state of the accounts.',
    takes: '{}',
    schema: z.object({}),
    run: async () => {
      const [mailboxes, important, followUps, drafts, accounts] = await Promise.all([
        call('mailboxes_list'),
        call('priority_unread'),
        call('follow_ups_list'),
        call('drafts_list'),
        call('accounts_list'),
      ]);
      const count = (...states: string[]) =>
        drafts.filter(({ state }) => states.includes(state)).length;
      const due = followUps.open.filter(({ dueAt }) => dueAt <= Date.now()).length;
      const inboxes = accounts.map((info) => {
        const box = mailboxes.find(
          ({ accountId, role }) => accountId === info.account.id && role === 'inbox',
        );
        const { label, detail } = statusOf(info);
        return `${info.account.name}: ${box?.unread ?? 0} unread of ${box?.total ?? 0} in the inbox. ${label}. ${detail}`;
      });
      return {
        note: 'Looked at the overview',
        data: [
          ...inboxes,
          `${important} important and unread`,
          `${followUps.open.length} follow-ups, ${due} due`,
          `${count('editing')} drafts, ${count('queued', 'sending')} waiting to be sent, ${count('failed', 'uncertain')} not sent`,
        ].join('\n'),
      };
    },
  }),
  find_people: ability({
    what: 'Finds the addresses of people the person has exchanged mail with or has as contacts.',
    takes: '{"name": text}',
    schema: z.object({ name: text.min(1) }),
    run: async ({ name }) => {
      const found = (await call('people_list', { search: name })).slice(0, 12);
      const lines = found.map(({ address, received, written, contact }) =>
        [
          full(address),
          `wrote ${received} times`,
          `was written to ${written} times`,
          ...(contact ? ['contact'] : []),
        ].join(' | '),
      );
      return {
        note: `Looked for “${name}” among your people: ${found.length} found`,
        data: lines.join('\n') || 'Nobody found.',
      };
    },
  }),
  list_follow_ups: ability({
    what: 'Lists reminders about answers, the next one first.',
    takes: '{}',
    schema: z.object({}),
    run: async () => {
      const { open } = await call('follow_ups_list');
      const lines = await Promise.all(
        open.slice(0, 30).map(async (one) => {
          const name = nameMessage(await summary(one.messageId));
          const who = one.kind === 'reply' ? 'waits for an answer from' : 'should answer';
          return `${name} | due ${stamp(one.dueAt)} | ${who} ${people(one.people)} | ${one.subject} | ${one.note}`;
        }),
      );
      return { note: 'Looked at your follow-ups', data: lines.join('\n') || 'There are none.' };
    },
  }),
  list_drafts: ability({
    what: 'Lists drafts and messages that wait to be sent, with short names such as d1.',
    takes: '{}',
    schema: z.object({}),
    run: async () => {
      const drafts = (await call('drafts_list')).slice(0, 30);
      const lines = drafts.map(({ id, state, sendAt, content }) => {
        const when = sendAt ? ` for ${stamp(sendAt)}` : '';
        const to = people(content.to) || 'nobody yet';
        return `${nameDraft(id)} | ${state}${when} | to ${to} | ${subjectOf(content)}`;
      });
      return { note: 'Looked at your drafts', data: lines.join('\n') || 'There are none.' };
    },
  }),
  find_files: ability({
    what: 'Finds attachments by file name, subject or sender.',
    takes: '{"search": text}',
    schema: z.object({ search: text }),
    run: async ({ search }) => {
      const request = {
        search,
        kind: null,
        accountId: null,
        sender: null,
        threadId: null,
        since: null,
        before: null,
        sort: 'newest',
        offset: 0,
        limit: 15,
      } as const;
      const files = await call('attachments_list', { request });
      const lines = await Promise.all(
        files.map(async (file) => {
          const name = nameMessage(await summary(file.messageId));
          return `${file.name} | in ${name} from ${full(file.from)} | ${stamp(file.receivedAt)} | ${file.subject}`;
        }),
      );
      return {
        note: `Looked for files “${search}”: ${files.length} found`,
        data: lines.join('\n') || 'Nothing found.',
      };
    },
  }),

  open_mail: ability({
    what: 'Shows a message on the screen.',
    takes: '{"message": "m1"}',
    schema: z.object({ message: text }),
    run: async ({ message }) => {
      const found = messageNamed(message);
      const [mailboxId] = found.mailboxIds;
      const { openView, openMessage } = useNavigation.getState();
      openView(mailboxId ? { kind: 'mailbox', mailboxId } : VIEWS.all);
      openMessage(found.id);
      return Promise.resolve({ note: `Opened “${subjectOf(found)}”` });
    },
  }),
  show_search: ability({
    what: 'Shows the results of a search on the screen. Takes the same query as find_mail.',
    takes: '{"query": text}',
    schema: z.object({ query: text }),
    run: ({ query }) => {
      useNavigation.getState().openSearch(query);
      return Promise.resolve({ note: `Showed the search “${query}”` });
    },
  }),
  open_place: ability({
    what: `Opens a part of VELORA: ${PLACES.map(({ id }) => id).join(', ')}, a kind of mail such as category:newsletters, or settings:NAME with one of ${SETTINGS.join(', ')}. Accounts, passwords, keys, backups, deleting for good and the assistant itself can only be changed there, by the person.`,
    takes: '{"place": text}',
    schema: z.object({ place: text }),
    run: ({ place }) => {
      const { openSettings, openView } = useNavigation.getState();
      const [group, name] = place.split(':');
      const target = PLACES.find(({ id }) => id === place);
      const category = CATEGORIES.find(({ value }) => value === name);
      let title: string;
      if (target) {
        openPlace(target);
        title = target.title;
      } else if (group === 'settings') {
        const section = SETTINGS.find((id) => id === name) ?? 'general';
        openSettings(section);
        title = `the settings, ${section}`;
      } else if (group === 'category' && category) {
        openView({ kind: 'category', category: category.value });
        title = category.label;
      } else throw new Problem(`There is no place “${place}”.`);
      return Promise.resolve({ note: `Opened ${title}` });
    },
  }),
  change_look: ability({
    what: 'Changes how VELORA looks.',
    takes:
      '{"theme"?: system|light|dark, "density"?: comfortable|compact, "readingPane"?: right|bottom, "readingSize"?: small|normal|large, "sidebarCollapsed"?: true|false, "reduceMotion"?: true|false}',
    schema: z
      .object({
        theme: z.enum(['system', 'light', 'dark']),
        density: z.enum(['comfortable', 'compact']),
        readingPane: z.enum(['right', 'bottom']),
        readingSize: z.enum(['small', 'normal', 'large']),
        sidebarCollapsed: z.boolean(),
        reduceMotion: z.boolean(),
      })
      .partial()
      .strict(),
    run: async (look, client) => {
      await saveSettings(client, look);
      const parts = Object.entries(look).map(([key, value]) => `${key} ${String(value)}`);
      return { note: `Changed the appearance: ${parts.join(', ')}` };
    },
  }),
  focus_mode: ability({
    what: 'Starts Focus Mode for some minutes, in which only important mail is announced. 0 ends it.',
    takes: '{"minutes": 0-480}',
    schema: z.object({ minutes: z.number().min(0).max(480) }),
    run: async ({ minutes }, client) => {
      const focusUntil = minutes === 0 ? 0 : Math.round(Date.now() + minutes * 60_000);
      await saveSettings(client, { focusUntil });
      if (minutes === 0) return { note: 'Ended Focus Mode' };
      useNavigation.getState().openView(VIEWS.priority);
      return { note: `Started Focus Mode until ${whenTime(new Date(focusUntil))}` };
    },
  }),
  check_mail: ability({
    what: 'Asks all mail servers for new messages. They arrive a moment later.',
    takes: '{}',
    schema: z.object({}),
    run: async (_, client) => {
      await call('sync_now', { account: null });
      await refresh(client, 'accounts');
      return { note: 'Asked the servers for new mail', data: 'Started. It is not finished yet.' };
    },
  }),
  write_draft: ability({
    what: 'Writes a message and opens it in the editor, where the person finishes and sends it. With "reply_to" it answers that message. Do not add a signature.',
    takes:
      '{"text": text, "to"?: [addresses], "cc"?: [], "bcc"?: [], "subject"?: text, "reply_to"?: "m1", "from"?: own address}',
    schema: z.object({
      text: text.min(1),
      to: list.nullish(),
      cc: list.nullish(),
      bcc: list.nullish(),
      subject: text.nullish(),
      reply_to: text.nullish(),
      from: text.nullish(),
    }),
    run: async (writing, client) => {
      const source = writing.reply_to ? messageNamed(writing.reply_to) : undefined;
      const { fill } = await filling(writing);
      await useCompose.getState().start(source ? 'reply' : 'new', source?.id, fill);
      await refresh(client, 'drafts');
      return {
        note: 'Opened a draft in the editor',
        data: 'The draft is open in the editor. It has not been sent.',
      };
    },
  }),
};

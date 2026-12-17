import type { QueryClient } from '@tanstack/react-query';
import { z } from 'zod';
import { useNavigation } from '@/app/router/navigation';
import { moveBack } from '@/features/mail/undo';
import { mailboxLabel } from '@/features/mail/views';
import { blankRule, describeAction, describeCondition } from '@/features/rules/ruleText';
import { FOLLOW_UPS, MAIL, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { people, plural, whenTime } from '@/lib/utilities/format';
import { useToasts } from '@/stores/toasts';
import type { MessageAction } from '@/types/generated/MessageAction';
import type { MessageSummary } from '@/types/generated/MessageSummary';
import type { RuleAction } from '@/types/generated/RuleAction';
import { ability, list, saveSettings, some, text, two, type Ability } from './ability';
import { offerAutoReply, cancelAutoReply } from './autoReply';
import type { Proposal } from './chatStore';
import { draftNamed, messageNamed, messagesNamed, Problem } from './names';
import { propose } from './writing';

/** A moment in the future that the assistant named in local time. */
function momentOf(value: string): number {
  const at = new Date(value).getTime();
  if (Number.isNaN(at)) throw new Problem(`“${value}” is not a time. Use 2026-12-31T09:00.`);
  if (at <= Date.now()) throw new Problem(`${value} has passed. Choose a time in the future.`);
  return at;
}
const laterOf = (at: string | null | undefined) => (at ? momentOf(at) : null);

async function mailboxNamed(name: string) {
  const all = await call('mailboxes_list');
  const wanted = name.toLowerCase();
  const found = all.filter((box) =>
    [box.path, box.name, mailboxLabel(box)].some((other) => other.toLowerCase() === wanted),
  );
  if (found.length === 1) return found[0]!;
  const problem = found.length > 1 ? 'Several mailboxes are' : 'No mailbox is';
  throw new Problem(`${problem} named “${name}”. There are: ${all.map((b) => b.path).join(', ')}`);
}

async function labelNamed(name: string) {
  const all = await call('labels_list');
  const found = all.find((label) => label.name.toLowerCase() === name.toLowerCase());
  if (found) return found;
  const names = all.map((label) => label.name).join(', ') || 'none';
  throw new Problem(`There is no label “${name}”. There are: ${names}`);
}

/** An action on messages, done when the person agrees. */
function onMessages(
  client: QueryClient,
  names: string[],
  action: MessageAction,
  title: string,
  done: string,
): Proposal {
  const messages: MessageSummary[] = messagesNamed(names);
  return {
    title: `${title}: ${plural(messages.length, 'message')}`,
    button: title,
    messages,
    carryOut: async () => {
      const ids = messages.map(({ id }) => id);
      const result = await call('messages_act', { ids, action, from: null });
      const { messageId, openMessage } = useNavigation.getState();
      if (result.undo.length > 0 && messageId && ids.includes(messageId)) openMessage(null);
      await refresh(client, ...MAIL);
      const note = `${done}: ${plural(result.changed, 'message')}.`;
      if (result.undo.length > 0) {
        const undo = { label: 'Undo', run: () => void moveBack(client, result) };
        useToasts.getState().show(note, { action: undo });
      }
      return { note };
    },
  };
}

const ACTIONS = {
  archive: { title: 'Archive', done: 'Archived', action: { type: 'archive' } },
  trash: { title: 'Move to trash', done: 'Moved to trash', action: { type: 'trash' } },
  spam: { title: 'Mark as spam', done: 'Marked as spam', action: { type: 'junk' } },
  inbox: { title: 'Move to inbox', done: 'Moved to inbox', action: { type: 'inbox' } },
  mark_read: { title: 'Mark as read', done: 'Marked as read', action: { type: 'read', on: true } },
  mark_unread: {
    title: 'Mark as unread',
    done: 'Marked as unread',
    action: { type: 'read', on: false },
  },
  star: { title: 'Star', done: 'Starred', action: { type: 'star', on: true } },
  unstar: { title: 'Remove the star', done: 'Star removed', action: { type: 'star', on: false } },
} as const satisfies Record<string, { title: string; done: string; action: MessageAction }>;
const ACTION_NAMES = Object.keys(ACTIONS) as (keyof typeof ACTIONS)[];

const ruleAction = z.object({
  do: z.enum(['markRead', 'star', 'archive', 'trash', 'move', 'label', 'silence', 'priority']),
  name: text.nullish(),
});
async function toRuleAction({ do: type, name }: z.output<typeof ruleAction>): Promise<RuleAction> {
  if (type === 'move') return { type, mailboxId: (await mailboxNamed(name ?? '')).id };
  if (type === 'label') return { type, labelId: (await labelNamed(name ?? '')).id };
  if (type === 'priority') return { type: 'setPriority', on: true };
  return { type };
}

const clock = text.regex(/^([01]\d|2[0-3]):[0-5]\d$/).transform((time) => {
  const [hours = 0, minutes = 0] = time.split(':').map(Number);
  return hours * 60 + minutes;
});
const SETTING_NAMES: Record<string, string> = {
  notifications: 'Notifications',
  notifyFollowUps: 'Follow-up notifications',
  notifyMail: 'Announce new mail',
  notifySound: 'Sound',
  quietHours: 'Quiet hours',
  quietFrom: 'Quiet from',
  quietUntil: 'Quiet until',
  undoSendSeconds: 'Seconds to take back a message',
  startScreen: 'Start screen',
  smartInbox: 'Kinds of mail above the inbox',
  followUpSuggestions: 'Suggest follow-ups',
};
function shownValue(key: string, value: unknown): string {
  if (typeof value === 'boolean') return value ? 'On' : 'Off';
  if (key.startsWith('quiet') && typeof value === 'number') {
    return `${two(Math.floor(value / 60))}:${two(value % 60)}`;
  }
  return value === 'commandCentre' ? 'Command Centre' : String(value);
}

const written = {
  text: text.min(1),
  cc: list.nullish(),
  bcc: list.nullish(),
  from: text.nullish(),
  at: text.nullish(),
};
const WRITTEN =
  '"text": text, "cc"?: [], "bcc"?: [], "from"?: own address, "at"?: "2026-12-31T09:00"';

/** What changes mail, sends it or changes how VELORA treats it. A card asks the person first. */
export const CHANGING: Record<string, Ability> = {
  auto_reply_once: ability({
    what: 'Only when the user explicitly requests automation. Reply once to the NEXT direct email from this message’s sender, on the same account. Exact text, no quotes. Expires on exit or within 24 hours. Ask for missing text.',
    takes: '{"message":"m1","text":"exact reply","until"?: "2026-12-31T09:00"}',
    schema: z
      .object({ message: text.min(1), text: text.min(1).max(4000), until: text.nullish() })
      .strict(),
    propose: ({ message, text, until }) =>
      offerAutoReply(
        messageNamed(message).id,
        text,
        until ? momentOf(until) : Date.now() + 86400000,
      ),
  }),
  cancel_auto_reply: ability({
    what: 'Cancel a previously approved automatic reply.',
    takes: '{}',
    schema: z.object({}),
    run: () => {
      cancelAutoReply();
      return Promise.resolve({ note: 'Automatic replies are off.' });
    },
  }),
  send_mail: ability({
    what: 'Sends a new message. "at" sends it later. Do not add a signature.',
    takes: `{"to": [addresses], "subject": text, ${WRITTEN}}`,
    schema: z.object({ ...written, to: some, subject: text.min(1) }),
    propose: async (mail, client) =>
      propose(client, { ...mail, kind: 'new', moment: laterOf(mail.at) }),
  }),
  reply: ability({
    what: 'Use this to send a threaded reply to the open or found message. Use the user’s exact wording when given. "all" answers everybody who got it. Do not add a signature.',
    takes: `{"message": "m1", "all"?: true|false, ${WRITTEN}}`,
    schema: z.object({ ...written, message: text, all: z.boolean().nullish() }),
    propose: async (mail, client) =>
      propose(client, {
        ...mail,
        kind: mail.all ? 'replyAll' : 'reply',
        source: messageNamed(mail.message),
        moment: laterOf(mail.at),
      }),
  }),
  forward: ability({
    what: 'Forwards a message with a text above it.',
    takes: `{"message": "m1", "to": [addresses], ${WRITTEN}}`,
    schema: z.object({ ...written, message: text, to: some }),
    propose: async (mail, client) =>
      propose(client, {
        ...mail,
        kind: 'forward',
        source: messageNamed(mail.message),
        moment: laterOf(mail.at),
      }),
  }),
  cancel_scheduled: ability({
    what: 'Takes back a message that waits to be sent. It becomes a draft again.',
    takes: '{"draft": "d1"}',
    schema: z.object({ draft: text }),
    propose: async ({ draft }, client) => {
      const { id, content } = await draftNamed(draft);
      return {
        title: 'Do not send this message',
        button: 'Take it back',
        facts: [
          ['To', people(content.to)],
          ['Subject', content.subject || 'No subject'],
        ],
        carryOut: async () => {
          await call('draft_unsend', { id });
          await refresh(client, 'drafts');
          return { note: 'It is a draft again and will not be sent.' };
        },
      };
    },
  }),

  act_on_mail: ability({
    what: 'Does one thing to messages.',
    takes: `{"messages": ["m1", "m2"], "action": ${ACTION_NAMES.join('|')}}`,
    schema: z.object({ messages: some, action: z.enum(ACTION_NAMES) }),
    propose: async ({ messages, action: name }, client) => {
      const { action, title, done } = ACTIONS[name];
      return Promise.resolve(onMessages(client, messages, action, title, done));
    },
  }),
  move_mail: ability({
    what: 'Moves messages to a mailbox of their account.',
    takes: '{"messages": ["m1"], "mailbox": name}',
    schema: z.object({ messages: some, mailbox: text }),
    propose: async ({ messages, mailbox }, client) => {
      const { id, path } = await mailboxNamed(mailbox);
      const action = { type: 'move', mailboxId: id } as const;
      return onMessages(client, messages, action, `Move to ${path}`, `Moved to ${path}`);
    },
  }),
  label_mail: ability({
    what: 'Adds a label to messages, or takes it away when "on" is false.',
    takes: '{"messages": ["m1"], "label": name, "on"?: true|false}',
    schema: z.object({ messages: some, label: text, on: z.boolean().nullish() }),
    propose: async ({ messages, label, on }, client) => {
      const { id, name } = await labelNamed(label);
      const action = { type: 'label', labelId: id, on: on ?? true } as const;
      const title = action.on ? `Label “${name}”` : `Remove the label “${name}”`;
      return onMessages(client, messages, action, title, 'Changed');
    },
  }),
  snooze_mail: ability({
    what: 'Hides messages from the inbox until a moment.',
    takes: '{"messages": ["m1"], "until": "2026-12-31T09:00"}',
    schema: z.object({ messages: some, until: text }),
    propose: async ({ messages, until: value }, client) => {
      const until = momentOf(value);
      const title = `Snooze until ${whenTime(new Date(until))}`;
      const action = { type: 'snooze', until } as const;
      return Promise.resolve(onMessages(client, messages, action, title, 'Snoozed'));
    },
  }),
  remind: ability({
    what: 'Sets a reminder to answer a message, or about an answer to a message the person sent.',
    takes: '{"message": "m1", "at": "2026-12-31T09:00", "note"?: text}',
    schema: z.object({ message: text, at: text, note: text.nullish() }),
    propose: async ({ message, at, note }, client) => {
      const found = messageNamed(message);
      const dueAt = momentOf(at);
      const when = whenTime(new Date(dueAt));
      const own = (await call('accounts_list'))
        .flatMap((info) => info.identities)
        .some(({ email }) => email.toLowerCase() === found.from.email.toLowerCase());
      return {
        title: `Remind me ${when}`,
        button: 'Set the reminder',
        messages: [found],
        facts: note ? [['Note', note]] : [],
        carryOut: async () => {
          const kind = own ? 'reply' : 'respond';
          await call('follow_up_set', { message: found.id, kind, dueAt, note: note ?? '' });
          await refresh(client, ...FOLLOW_UPS);
          return { note: `You will be reminded ${when}.` };
        },
      };
    },
  }),
  finish_follow_up: ability({
    what: 'Marks the reminder about a message as done.',
    takes: '{"message": "m1"}',
    schema: z.object({ message: text }),
    propose: async ({ message }, client) => {
      const found = messageNamed(message);
      const all = await call('follow_ups_of', { message: found.id });
      const open = all.filter(({ state }) => state === 'open');
      if (open.length === 0) throw new Problem('There is no reminder about this message.');
      return {
        title: 'Mark the reminder as done',
        button: 'Mark as done',
        messages: [found],
        carryOut: async () => {
          for (const { id } of open) await call('follow_up_resolve', { id, done: true });
          await refresh(client, ...FOLLOW_UPS);
          return { note: 'Marked as done.' };
        },
      };
    },
  }),

  create_label: ability({
    what: 'Creates a label.',
    takes: '{"name": text}',
    schema: z.object({ name: text.min(1) }),
    propose: async ({ name }, client) =>
      Promise.resolve({
        title: `Create the label “${name}”`,
        button: 'Create',
        carryOut: async () => {
          await call('label_create', { name });
          await refresh(client, 'labels');
          return { note: `Created the label “${name}”.` };
        },
      }),
  }),
  create_rule: ability({
    what: 'Creates a rule for mail that arrives from now on. "field" is from, to, subject, body or fileName. "test" is contains, notContains or is. The actions move and label need the name of a mailbox or label.',
    takes:
      '{"name": text, "all"?: true|false, "conditions": [{"field": text, "test": text, "value": text}], "actions": [{"do": markRead|star|archive|trash|move|label|silence|priority, "name"?: text}]}',
    schema: z.object({
      name: text.min(1),
      all: z.boolean().nullish(),
      conditions: z
        .array(
          z.object({
            field: z.enum(['from', 'to', 'subject', 'body', 'fileName']),
            test: z.enum(['contains', 'notContains', 'is']),
            value: text.min(1),
          }),
        )
        .min(1),
      actions: z.array(ruleAction).min(1),
    }),
    propose: async ({ name, all, conditions, actions }, client) => {
      const rule = {
        ...blankRule(),
        name,
        matchAll: all ?? true,
        conditions,
        actions: await Promise.all(actions.map(toRuleAction)),
      };
      const [mailboxes, labels, preview] = await Promise.all([
        call('mailboxes_list'),
        call('labels_list'),
        call('rule_preview', { rule }),
      ]);
      const then = rule.actions.map((one) => describeAction(one, { mailboxes, labels }));
      return {
        title: `Create the rule “${name}”`,
        button: 'Create the rule',
        facts: [
          ['When', rule.conditions.map(describeCondition).join(rule.matchAll ? ' and ' : ' or ')],
          ['Then', then.join(', ')],
          ['Would match', `${preview.messages.length} of the last ${preview.checked} messages`],
        ],
        carryOut: async () => {
          await call('rule_save', { rule });
          await refresh(client, 'rules');
          return { note: `Created the rule “${name}”.` };
        },
      };
    },
  }),
  save_contact: ability({
    what: 'Adds somebody to the contacts.',
    takes: '{"name": text, "email": address}',
    schema: z.object({ name: text.min(1), email: text.min(3) }),
    propose: async ({ name, email }, client) =>
      Promise.resolve({
        title: 'Add a contact',
        button: 'Add',
        facts: [
          ['Name', name],
          ['Address', email],
        ],
        carryOut: async () => {
          await call('contact_save', { contact: { id: '', name, emails: [email], notes: '' } });
          await refresh(client, 'people');
          return { note: `Added ${name} to your contacts.` };
        },
      }),
  }),
  change_settings: ability({
    what: 'Changes notifications and behaviour. Times are local.',
    takes:
      '{"notifications"?: true|false, "notifyMail"?: all|priority|none, "notifySound"?: true|false, "notifyFollowUps"?: true|false, "quietHours"?: true|false, "quietFrom"?: "22:00", "quietUntil"?: "07:00", "undoSendSeconds"?: 0-30, "startScreen"?: commandCentre|inbox, "smartInbox"?: true|false, "followUpSuggestions"?: true|false}',
    schema: z
      .object({
        notifications: z.boolean(),
        notifyMail: z.enum(['all', 'priority', 'none']),
        notifySound: z.boolean(),
        notifyFollowUps: z.boolean(),
        quietHours: z.boolean(),
        quietFrom: clock,
        quietUntil: clock,
        undoSendSeconds: z.int().min(0).max(30),
        startScreen: z.enum(['commandCentre', 'inbox']),
        smartInbox: z.boolean(),
        followUpSuggestions: z.boolean(),
      })
      .partial()
      .strict()
      .refine((change) => Object.keys(change).length > 0, 'No setting was named.'),
    propose: async (change, client) =>
      Promise.resolve({
        title: 'Change settings',
        button: 'Change',
        facts: Object.entries(change).map(([key, value]) => [
          SETTING_NAMES[key] ?? key,
          shownValue(key, value),
        ]),
        carryOut: async () => {
          await saveSettings(client, change);
          return { note: 'Settings changed.' };
        },
      }),
  }),
};

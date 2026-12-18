import { mockConvertFileSrc, mockIPC } from '@tauri-apps/api/mocks';
import type { Commands } from '@/lib/tauri/bridge';
import type { Account } from '@/types/generated/Account';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import type { AppSettings } from '@/types/generated/AppSettings';
import type { Draft } from '@/types/generated/Draft';
import type { FollowUp } from '@/types/generated/FollowUp';
import type { Mailbox } from '@/types/generated/Mailbox';
import type { MessageDetail } from '@/types/generated/MessageDetail';
import type { Rule } from '@/types/generated/Rule';
import type { SenderPreference } from '@/types/generated/SenderPreference';
import type { SystemStatus } from '@/types/generated/SystemStatus';

export const DEFAULT_SETTINGS: AppSettings = {
  setupStep: 'done',
  theme: 'system',
  density: 'comfortable',
  sidebarCollapsed: false,
  readingPaneVisible: true,
  readingPane: 'right',
  readingSize: 'normal',
  messageListWidth: 384,
  reduceMotion: true,
  startScreen: 'inbox',
  homeSections: [
    'traffic',
    'categories',
    'priority',
    'needsReply',
    'followUps',
    'recent',
    'senders',
    'scheduled',
    'snoozed',
    'drafts',
    'accounts',
  ],
  sidebarHidden: [],
  sidebarFolded: [],
  pinnedMailboxes: [],
  shortcuts: {},
  smartInbox: true,
  priorityContacts: true,
  priorityConversations: true,
  priorityMarked: true,
  followUpSuggestions: true,
  notifications: true,
  notifyMail: 'all',
  notifyInFront: true,
  notifySound: true,
  notifyActions: ['star', 'delete'],
  notifyFollowUps: true,
  notifySent: true,
  mutedAccounts: [],
  quietHours: false,
  quietFrom: 22 * 60,
  quietUntil: 7 * 60,
  focusUntil: 0,
  keepRunning: false,
  lookForUpdates: true,
  undoSendSeconds: 8,
  assistant: 'off',
  assistantService: 'openAi',
  assistantUrl: '',
  assistantModel: '',
  assistantConsent: '',
  assistantChatConsent: '',
  seenVersion: '',
  tourPending: false,
};

export const READY: SystemStatus = {
  appVersion: '0.1.0',
  os: 'linux',
  arch: 'x86_64',
  core: { state: 'ready', schemaVersion: 4, sqliteVersion: '3.50.0' },
  updates: 'off',
};

const ACCOUNT: Account = {
  id: 'a1',
  name: 'Work',
  email: 'ann@example.org',
  provider: 'custom',
  protocol: 'imap',
  auth: 'password',
  username: 'ann@example.org',
  incoming: { host: 'imap.example.org', port: 993, security: 'tls' },
  outgoing: { host: 'smtp.example.org', port: 465, security: 'tls' },
  outgoingSignIn: 'same',
  outgoingUsername: '',
  syncDays: 90,
  deleteAfterDays: null,
  lastSyncAt: null,
};

export const WORK: AccountInfo = {
  account: ACCOUNT,
  status: { state: 'idle' },
  pending: 0,
  identities: [
    {
      id: 'i1',
      accountId: 'a1',
      name: 'Ann Lee',
      email: 'ann@example.org',
      signature: '',
      isDefault: true,
    },
  ],
};

const mailbox = (id: string, name: string, role: Mailbox['role']): Mailbox => ({
  id,
  accountId: 'a1',
  name,
  path: name,
  role,
  unread: 0,
  total: 0,
});

const MAILBOXES = [
  mailbox('inbox', 'INBOX', 'inbox'),
  mailbox('archive', 'Archive', 'archive'),
  mailbox('trash', 'Trash', 'trash'),
  mailbox('junk', 'Junk', 'junk'),
  mailbox('projects', 'Projects', null),
];

export function message(id: string, change: Partial<MessageDetail> = {}): MessageDetail {
  return {
    id,
    accountId: 'a1',
    threadId: `t-${id}`,
    threadCount: 1,
    from: { name: 'Sam Roe', email: 'sam@example.org' },
    to: [{ name: 'Ann Lee', email: 'ann@example.org' }],
    cc: [],
    bcc: [],
    replyTo: [],
    subject: `Subject ${id}`,
    preview: `Preview ${id}`,
    receivedAt: Date.now() - Number(id.replace(/\D/g, '')) * 60_000,
    read: false,
    starred: false,
    answered: false,
    forwarded: false,
    hasAttachments: false,
    snoozedUntil: null,
    labels: [],
    mailboxIds: ['inbox'],
    body: 'present',
    text: `Text of ${id}`,
    hasHtml: false,
    hasRemoteContent: false,
    attachments: [],
    crypto: null,
    size: 1000,
    category: 'people',
    categoryReason: 'Written by a person.',
    priority: false,
    priorityReason: '',
    followUpAt: null,
    unsubscribes: false,
    ...change,
  };
}

type Handlers = {
  [Name in keyof Commands]?: (
    args: Commands[Name]['args'],
  ) => Commands[Name]['result'] | Promise<Commands[Name]['result']>;
};

interface World {
  settings: AppSettings;
  accounts: AccountInfo[];
  messages: MessageDetail[];
  drafts: Draft[];
  followUps: FollowUp[];
  preferences: SenderPreference[];
  rules: Rule[];
}

/** What Rust sends when a command fails. */
export const failure = (code: string, message: string) => ({ code, message });

/**
 * Stands in for the Rust side of the bridge, so that tests exercise the real `call` function.
 * Keeps a small mailbox; single commands can be replaced through `handlers`.
 */
export function fakeCore(options: Partial<World> & { handlers?: Handlers } = {}) {
  const calls: { name: string; args: unknown }[] = [];
  const world: World = {
    accounts: [WORK],
    messages: [message('m1'), message('m2'), message('m3')],
    drafts: [],
    followUps: [],
    preferences: [],
    rules: [],
    ...options,
    settings: { ...DEFAULT_SETTINGS, ...options.settings },
  };
  const find = (id: string) => {
    const found = world.messages.find((message) => message.id === id);
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- the shape Rust sends
    if (!found) throw failure('notFound', 'This no longer exists.');
    return found;
  };
  const draftOf = (id: string) => world.drafts.find((draft) => draft.id === id)!;
  const change = (id: string, part: Partial<Draft>) => {
    world.drafts = world.drafts.map((draft) => (draft.id === id ? { ...draft, ...part } : draft));
    return draftOf(id);
  };

  const handlers: Handlers = {
    system_status: () => READY,
    link_open: () => null,
    notice_state: () => true,
    notice_test: () => null,
    notice_settings_open: () => null,
    settings_get: () => world.settings,
    settings_update: ({ patch }) => (world.settings = { ...world.settings, ...patch }),
    settings_reset: () => (world.settings = DEFAULT_SETTINGS),
    autostart_get: () => false,
    sync_now: () => null,
    accounts_list: () => world.accounts,
    identity_save: ({ identity }) => {
      world.accounts = world.accounts.map((info) => ({
        ...info,
        identities: info.identities.map((old) => (old.id === identity.id ? identity : old)),
      }));
      return identity;
    },
    mailboxes_list: () =>
      MAILBOXES.map((box) => {
        const inside = world.messages.filter((message) => message.mailboxIds.includes(box.id));
        const unread = inside.filter((message) => !message.read).length;
        return { ...box, total: inside.length, unread };
      }),
    messages_list: ({ request: { view, filter, query } }) => {
      const role = view.kind === 'unified' ? view.role : null;
      const box = MAILBOXES.find((b) => b.role === role)?.id;
      const messages = world.messages.filter((message) => {
        if (view.kind === 'unified' && !message.mailboxIds.includes(box ?? '')) return false;
        if (view.kind === 'mailbox' && !message.mailboxIds.includes(view.mailboxId)) return false;
        if (view.kind === 'starred' && !message.starred) return false;
        if (view.kind === 'priority' && !message.priority) return false;
        if (view.kind === 'category' && message.category !== view.category) return false;
        if (view.kind === 'snoozed' && message.snoozedUntil === null) return false;
        if (filter === 'unread' && message.read) return false;
        return `${message.subject} ${message.text}`.toLowerCase().includes(query.toLowerCase());
      });
      return { messages, next: null };
    },
    message_open: ({ id }) => ({ detail: find(id), showRemote: false }),
    conversation_get: ({ id }) => {
      const { threadId } = find(id);
      return world.messages.filter((message) => message.threadId === threadId);
    },
    messages_act: ({ ids, action }) => {
      const target = {
        archive: 'archive',
        trash: 'trash',
        junk: 'junk',
        inbox: 'inbox',
        move: action.type === 'move' ? action.mailboxId : '',
      }[action.type as string];
      const undo = ids.map((id) => ({ mailboxId: find(id).mailboxIds[0]!, ids: [id] }));
      world.messages = world.messages
        .filter((message) => action.type !== 'deleteForever' || !ids.includes(message.id))
        .map((message) => {
          if (!ids.includes(message.id)) return message;
          if (action.type === 'read') return { ...message, read: action.on };
          if (action.type === 'star') return { ...message, starred: action.on };
          return target ? { ...message, mailboxIds: [target] } : message;
        });
      return { changed: ids.length, undo: target ? undo : [] };
    },
    sender_trust: () => null,
    senders_trusted: () => [],
    labels_list: () => [],
    rules_list: () => world.rules,
    rule_save: ({ rule }) => {
      const old = world.rules.some(({ id }) => id === rule.id);
      world.rules = old
        ? world.rules.map((other) => (other.id === rule.id ? rule : other))
        : [...world.rules, rule];
      return null;
    },
    rules_order: ({ ids }) => {
      world.rules = ids.map((id) => world.rules.find((rule) => rule.id === id)!);
      return null;
    },
    rule_preview: () => ({ checked: 3, messages: world.messages.slice(0, 1) }),
    rule_runs: () => [],
    follow_ups_list: () => ({
      open: world.followUps.filter(({ state }) => state === 'open'),
      resolved: world.followUps.filter(({ state }) => state !== 'open'),
    }),
    follow_ups_of: ({ message }) => world.followUps.filter((one) => one.messageId === message),
    follow_up_set: ({ message: id, kind, dueAt, note }) => {
      const { accountId, threadId, subject, from, receivedAt } = find(id);
      world.followUps = [
        ...world.followUps.filter((one) => one.messageId !== id),
        {
          id: `f-${id}`,
          accountId,
          messageId: id,
          threadId,
          kind,
          state: 'open',
          subject,
          people: [from],
          messageAt: receivedAt,
          dueAt,
          note,
          createdAt: Date.now(),
          resolvedAt: null,
        },
      ];
      return null;
    },
    follow_up_resolve: ({ id, done }) => {
      world.followUps = world.followUps.map((one) =>
        one.id === id
          ? { ...one, state: done ? 'done' : 'open', resolvedAt: done ? Date.now() : null }
          : one,
      );
      return null;
    },
    follow_up_suggestions: () => [],
    timeline_list: () => [],
    priority_unread: () => world.messages.filter((one) => one.priority && !one.read).length,
    inbox_kinds: () =>
      [...new Set(world.messages.map(({ category }) => category))].flatMap((category) => {
        const inside = world.messages.filter(
          (one) => one.category === category && one.mailboxIds.includes('inbox'),
        );
        const unread = inside.filter((one) => !one.read).length;
        return category && inside.length > 0 ? [{ category, total: inside.length, unread }] : [];
      }),
    mail_statistics: ({ request: { days } }) => {
      const received = days.slice(1).map((end, index) => {
        const inside = ({ receivedAt: at }: MessageDetail) => at >= days[index]! && at < end;
        return world.messages.filter(inside).length;
      });
      return {
        received,
        sent: received.map(() => 0),
        categories: [{ category: 'people', count: world.messages.length }],
        senders: [{ sender: message('m1').from, count: world.messages.length }],
      };
    },
    newsletters_list: () => [],
    attachments_list: () => [],
    people_list: () => [],
    sender_preferences_list: () => world.preferences,
    sender_preference_save: ({ preference }) => {
      world.preferences = [
        ...world.preferences.filter(({ email }) => email !== preference.email),
        preference,
      ];
      return null;
    },
    account_diagnostics: ({ id }) => ({
      accountId: id,
      status: world.accounts[0]!.status,
      connectedAt: Date.now(),
      lastSyncAt: null,
      pushes: true,
      capabilities: ['IDLE'],
      lastError: null,
      lastErrorAt: null,
      failures: 0,
      changes: [],
      activity: [],
    }),
    assistant_status: () => ({
      enabled: false,
      local: false,
      origin: '',
      hasKey: false,
      needsConsent: false,
      needsChatConsent: false,
      problem: null,
    }),
    contacts_list: () => [],
    addresses_suggest: () => [],
    keys_list: () => [],
    storage_report: () => ({ messages: 3, databaseBytes: 1000, filesBytes: 2000, pending: [] }),
    drafts_list: () => world.drafts,
    draft_get: ({ id }) => draftOf(id),
    draft_create: ({ kind, source }) => {
      const from = source ? find(source) : null;
      const draft: Draft = {
        id: `d${world.drafts.length + 1}`,
        accountId: 'a1',
        kind,
        sourceId: source,
        content: {
          identityId: 'i1',
          to: from ? [from.from] : [],
          cc: [],
          bcc: [],
          subject: from ? `Re: ${from.subject}` : '',
          html: '<p></p>',
          text: '',
          sign: false,
          encrypt: false,
          followUpAt: null,
        },
        attachments: [],
        state: 'editing',
        error: null,
        sendAt: null,
        updatedAt: Date.now(),
      };
      world.drafts = [draft, ...world.drafts];
      return draft;
    },
    draft_save: ({ id, content }) => change(id, { content }),
    draft_send: ({ id, sendAt }) => {
      change(id, { state: 'queued', sendAt });
      return null;
    },
    draft_unsend: ({ id }) => change(id, { state: 'editing', sendAt: null }),
    draft_delete: ({ id }) => {
      world.drafts = world.drafts.filter((draft) => draft.id !== id);
      return null;
    },
    ...options.handlers,
  };

  mockIPC(
    (name, args) => {
      calls.push({ name, args });
      const handler = handlers[name as keyof Commands] as ((args: unknown) => unknown) | undefined;
      if (!handler) throw new Error(`Unexpected command ${name}`);
      return handler(args);
    },
    { shouldMockEvents: true },
  );
  mockConvertFileSrc('linux');
  return {
    world,
    /** The arguments of every call of a command so far. */
    calls: <Name extends keyof Commands>(name: Name) =>
      calls
        .filter((entry) => entry.name === name)
        .map((entry) => entry.args) as Commands[Name]['args'][],
  };
}

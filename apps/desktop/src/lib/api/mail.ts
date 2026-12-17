import {
  infiniteQueryOptions,
  keepPreviousData,
  queryOptions,
  type QueryClient,
} from '@tanstack/react-query';
import { call } from '@/lib/tauri/bridge';
import { localDates } from '@/lib/utilities/search';
import type { AttachmentRequest } from '@/types/generated/AttachmentRequest';
import type { ListCursor } from '@/types/generated/ListCursor';
import type { ListFilter } from '@/types/generated/ListFilter';
import type { MailChange } from '@/types/generated/MailChange';
import type { MailView } from '@/types/generated/MailView';
import type { TimelineRequest } from '@/types/generated/TimelineRequest';

const PAGE = 100;

export const accountsQuery = queryOptions({
  queryKey: ['accounts'],
  queryFn: () => call('accounts_list'),
});
export const mailboxesQuery = queryOptions({
  queryKey: ['mailboxes'],
  queryFn: () => call('mailboxes_list'),
});
export const labelsQuery = queryOptions({
  queryKey: ['labels'],
  queryFn: () => call('labels_list'),
});
export const draftsQuery = queryOptions({
  queryKey: ['drafts'],
  queryFn: () => call('drafts_list'),
});
export const rulesQuery = queryOptions({
  queryKey: ['rules'],
  queryFn: () => call('rules_list'),
});
export const ruleRunsQuery = queryOptions({
  queryKey: ['ruleRuns'],
  queryFn: () => call('rule_runs', { rule: null }),
});
export const keysQuery = queryOptions({ queryKey: ['keys'], queryFn: () => call('keys_list') });
export const trustedQuery = queryOptions({
  queryKey: ['trusted'],
  queryFn: () => call('senders_trusted'),
});
export const storageQuery = queryOptions({
  queryKey: ['storage'],
  queryFn: () => call('storage_report'),
});
export const messageQuery = (id: string) =>
  queryOptions({
    queryKey: ['message', id],
    queryFn: () => call('message_open', { id }),
    gcTime: 60_000,
  });
export const conversationQuery = (id: string) =>
  queryOptions({
    queryKey: ['conversation', id],
    queryFn: () => call('conversation_get', { id }),
    gcTime: 60_000,
  });
export const messagesQuery = (view: MailView, filter: ListFilter, query: string) =>
  infiniteQueryOptions({
    queryKey: ['messages', view, filter, query],
    queryFn: ({ pageParam }) =>
      call('messages_list', {
        request: {
          view,
          filter,
          query: localDates(query, new Date()),
          after: pageParam,
          limit: PAGE,
        },
      }),
    initialPageParam: null as ListCursor | null,
    getNextPageParam: (page) => page.next,
    gcTime: 60_000,
  });
/** The newest messages of a view, for places that only show a few. */
export const latestQuery = (view: MailView, filter: ListFilter, limit: number) =>
  queryOptions({
    queryKey: ['latest', view, filter, limit],
    queryFn: async () => {
      const request = { view, filter, query: '', after: null, limit };
      return (await call('messages_list', { request })).messages;
    },
  });

export const priorityUnreadQuery = queryOptions({
  queryKey: ['priorityUnread'],
  queryFn: () => call('priority_unread'),
});
/** How many messages of each kind are in the inboxes. */
export const inboxKindsQuery = queryOptions({
  queryKey: ['inboxKinds'],
  queryFn: () => call('inbox_kinds'),
});
/** Counts of stored mail. `days` are the starts of the days and the end of the last one. */
export const statisticsQuery = (days: number[]) =>
  queryOptions({
    queryKey: ['statistics', days[0]],
    queryFn: () => call('mail_statistics', { request: { days, since: days[0] ?? 0 } }),
    placeholderData: keepPreviousData,
  });
export const followUpsQuery = queryOptions({
  queryKey: ['followUps'],
  queryFn: () => call('follow_ups_list'),
});
export const followUpsOfQuery = (message: string) =>
  queryOptions({
    queryKey: ['followUps', message],
    queryFn: () => call('follow_ups_of', { message }),
    gcTime: 60_000,
  });
export const suggestionsQuery = queryOptions({
  queryKey: ['suggestions'],
  queryFn: () => call('follow_up_suggestions'),
});
export const timelineQuery = (request: Omit<TimelineRequest, 'before' | 'limit'>, limit: number) =>
  infiniteQueryOptions({
    queryKey: ['timeline', request, limit],
    queryFn: ({ pageParam }) =>
      call('timeline_list', { request: { ...request, before: pageParam, limit } }),
    initialPageParam: null as number | null,
    getNextPageParam: (page) => (page.length < limit ? null : (page.at(-1)?.at ?? null)),
    gcTime: 60_000,
  });
export const newslettersQuery = queryOptions({
  queryKey: ['newsletters'],
  queryFn: () => call('newsletters_list'),
});
export const attachmentsQuery = (request: Omit<AttachmentRequest, 'offset'>) =>
  infiniteQueryOptions({
    queryKey: ['attachments', request],
    queryFn: ({ pageParam }) =>
      call('attachments_list', { request: { ...request, offset: pageParam } }),
    initialPageParam: 0,
    getNextPageParam: (page, pages) =>
      page.length < request.limit ? null : pages.length * request.limit,
    placeholderData: keepPreviousData,
    gcTime: 60_000,
  });
export const attachmentPreviewQuery = (id: string) =>
  queryOptions({
    queryKey: ['attachmentPreview', id],
    queryFn: () => call('attachment_preview', { id }),
    // Pictures are large, so they are not kept.
    gcTime: 0,
  });
export const peopleQuery = (search: string) =>
  queryOptions({
    queryKey: ['people', 'list', search],
    queryFn: () => call('people_list', { search }),
    placeholderData: keepPreviousData,
  });
export const personQuery = (email: string) =>
  queryOptions({
    queryKey: ['people', 'one', email],
    queryFn: () => call('person_get', { email }),
    gcTime: 60_000,
  });
export const senderPreferencesQuery = queryOptions({
  queryKey: ['people', 'preferences'],
  queryFn: () => call('sender_preferences_list'),
});
export const diagnosticsQuery = (id: string) =>
  queryOptions({
    queryKey: ['diagnostics', id],
    queryFn: () => call('account_diagnostics', { id }),
    gcTime: 60_000,
  });
export const assistantQuery = queryOptions({
  queryKey: ['assistant'],
  queryFn: () => call('assistant_status'),
});

export type Topic =
  | 'accounts'
  | 'mailboxes'
  | 'messages'
  | 'latest'
  | 'message'
  | 'conversation'
  | 'labels'
  | 'drafts'
  | 'rules'
  | 'ruleRuns'
  | 'keys'
  | 'trusted'
  | 'storage'
  | 'priorityUnread'
  | 'inboxKinds'
  | 'statistics'
  | 'followUps'
  | 'suggestions'
  | 'timeline'
  | 'newsletters'
  | 'attachments'
  | 'people'
  | 'diagnostics'
  | 'assistant';

/** Everything that is read from stored messages. */
export const MAIL: Topic[] = [
  'mailboxes',
  'messages',
  'latest',
  'message',
  'conversation',
  'labels',
  'priorityUnread',
  'inboxKinds',
  'statistics',
  'followUps',
  'suggestions',
  'timeline',
  'newsletters',
  'attachments',
  'people',
];

const LISTS: Topic[] = [
  'mailboxes',
  'messages',
  'latest',
  'priorityUnread',
  'inboxKinds',
  'newsletters',
];

/** What each kind of change can make different, so that only that is read again. */
export const AFFECTED: Record<MailChange, Topic[]> = {
  added: [
    ...LISTS,
    'statistics',
    'conversation',
    'suggestions',
    'timeline',
    'attachments',
    'people',
    'storage',
  ],
  removed: [...MAIL, 'storage'],
  flags: [...LISTS, 'message', 'conversation', 'suggestions'],
  content: ['messages', 'latest', 'message', 'conversation', 'attachments', 'storage'],
  sorted: [...LISTS, 'statistics', 'message', 'people', 'ruleRuns', 'timeline'],
  mailboxes: ['mailboxes', 'messages', 'latest'],
  other: [...MAIL, 'storage', 'ruleRuns'],
};

/** What a follow-up shows up in. */
export const FOLLOW_UPS: Topic[] = [
  'followUps',
  'suggestions',
  'messages',
  'latest',
  'message',
  'timeline',
  'people',
];

/** Reads the named topics again where they are shown. */
export const refresh = (client: QueryClient, ...topics: Topic[]) =>
  Promise.all([...new Set(topics)].map((topic) => client.invalidateQueries({ queryKey: [topic] })));

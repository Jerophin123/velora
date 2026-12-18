import { z } from 'zod';
import type { AppSettings } from '@/types/generated/AppSettings';

/** Mirrors MESSAGE_LIST_WIDTH in crates/settings/src/model.rs, which has the final say. */
export const LIST_WIDTH = { min: 280, max: 640 } as const;

export const clampListWidth = (width: number) =>
  Math.round(Math.min(LIST_WIDTH.max, Math.max(LIST_WIDTH.min, width)));

const names = z.array(z.string());
const minute = z.int().min(0).max(1439);

export const appSettingsSchema = z.object({
  setupStep: z.enum([
    'welcome',
    'account',
    'verify',
    'identity',
    'appearance',
    'workspace',
    'complete',
    'done',
  ]),
  theme: z.enum(['system', 'light', 'dark']),
  density: z.enum(['comfortable', 'compact']),
  sidebarCollapsed: z.boolean(),
  readingPaneVisible: z.boolean(),
  readingPane: z.enum(['right', 'bottom']),
  readingSize: z.enum(['small', 'normal', 'large']),
  messageListWidth: z.int().min(LIST_WIDTH.min).max(LIST_WIDTH.max),
  reduceMotion: z.boolean(),
  startScreen: z.enum(['commandCentre', 'inbox']),
  homeSections: z.array(
    z.enum([
      'priority',
      'needsReply',
      'followUps',
      'recent',
      'scheduled',
      'snoozed',
      'drafts',
      'accounts',
      'activity',
      'traffic',
      'categories',
      'senders',
    ]),
  ),
  sidebarHidden: names,
  sidebarFolded: names,
  pinnedMailboxes: names,
  shortcuts: z.record(z.string(), z.string()),
  smartInbox: z.boolean(),
  priorityContacts: z.boolean(),
  priorityConversations: z.boolean(),
  priorityMarked: z.boolean(),
  followUpSuggestions: z.boolean(),
  notifications: z.boolean(),
  notifyMail: z.enum(['all', 'priority', 'none']),
  notifyInFront: z.boolean(),
  notifySound: z.boolean(),
  notifyActions: z.array(z.enum(['star', 'delete', 'archive', 'markRead'])),
  notifyFollowUps: z.boolean(),
  notifySent: z.boolean(),
  mutedAccounts: names,
  quietHours: z.boolean(),
  quietFrom: minute,
  quietUntil: minute,
  focusUntil: z.number(),
  keepRunning: z.boolean(),
  lookForUpdates: z.boolean(),
  undoSendSeconds: z.int().min(0),
  assistant: z.enum(['off', 'local', 'external']),
  assistantService: z.enum(['openAi', 'anthropic', 'openRouter', 'huggingFace']),
  assistantUrl: z.string(),
  assistantModel: z.string(),
  assistantConsent: z.string(),
  assistantChatConsent: z.string(),
  seenVersion: z.string(),
  tourPending: z.boolean(),
}) satisfies z.ZodType<AppSettings>;

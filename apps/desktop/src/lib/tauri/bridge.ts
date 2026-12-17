import { convertFileSrc, invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { z } from 'zod';
import type { AccountConfig } from '@/types/generated/AccountConfig';
import type { AccountDiagnostics } from '@/types/generated/AccountDiagnostics';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import type { AccountSuggestion } from '@/types/generated/AccountSuggestion';
import type { ActionResult } from '@/types/generated/ActionResult';
import type { Address } from '@/types/generated/Address';
import type { AppSettings } from '@/types/generated/AppSettings';
import type { AssistantAnswer } from '@/types/generated/AssistantAnswer';
import type { AssistantStatus } from '@/types/generated/AssistantStatus';
import type { AssistantTask } from '@/types/generated/AssistantTask';
import type { AttachmentEntry } from '@/types/generated/AttachmentEntry';
import type { AttachmentPreview } from '@/types/generated/AttachmentPreview';
import type { AttachmentRequest } from '@/types/generated/AttachmentRequest';
import type { ChatTurn } from '@/types/generated/ChatTurn';
import type { CleanUp } from '@/types/generated/CleanUp';
import type { CommandError } from '@/types/generated/CommandError';
import type { ComposeKind } from '@/types/generated/ComposeKind';
import type { ConnectionResult } from '@/types/generated/ConnectionResult';
import type { Contact } from '@/types/generated/Contact';
import type { CoreEvent } from '@/types/generated/CoreEvent';
import type { Draft } from '@/types/generated/Draft';
import type { DraftContent } from '@/types/generated/DraftContent';
import type { FollowUp } from '@/types/generated/FollowUp';
import type { FollowUpKind } from '@/types/generated/FollowUpKind';
import type { FollowUps } from '@/types/generated/FollowUps';
import type { FollowUpSuggestion } from '@/types/generated/FollowUpSuggestion';
import type { InboxKind } from '@/types/generated/InboxKind';
import type { Identity } from '@/types/generated/Identity';
import type { KeyInfo } from '@/types/generated/KeyInfo';
import type { Label } from '@/types/generated/Label';
import type { ListRequest } from '@/types/generated/ListRequest';
import type { Mailbox } from '@/types/generated/Mailbox';
import type { MailStatistics } from '@/types/generated/MailStatistics';
import type { MessageAction } from '@/types/generated/MessageAction';
import type { MessagePage } from '@/types/generated/MessagePage';
import type { MessageSummary } from '@/types/generated/MessageSummary';
import type { Newsletter } from '@/types/generated/Newsletter';
import type { OpenMessage } from '@/types/generated/OpenMessage';
import type { PersonProfile } from '@/types/generated/PersonProfile';
import type { PersonSummary } from '@/types/generated/PersonSummary';
import type { Protocol } from '@/types/generated/Protocol';
import type { Provider } from '@/types/generated/Provider';
import type { Rule } from '@/types/generated/Rule';
import type { RulePreview } from '@/types/generated/RulePreview';
import type { RuleRun } from '@/types/generated/RuleRun';
import type { SenderPreference } from '@/types/generated/SenderPreference';
import type { SettingsPatch } from '@/types/generated/SettingsPatch';
import type { SettingsUpdated } from '@/types/generated/SettingsUpdated';
import type { SignInProof } from '@/types/generated/SignInProof';
import type { StatisticsRequest } from '@/types/generated/StatisticsRequest';
import type { StorageReport } from '@/types/generated/StorageReport';
import type { SystemStatus } from '@/types/generated/SystemStatus';
import type { TimelineEntry } from '@/types/generated/TimelineEntry';
import type { TimelineRequest } from '@/types/generated/TimelineRequest';

type Command<Args, Result> = { args: Args; result: Result };
type None = undefined;
type Id = { id: string };

/** Every command the Rust shell exposes. Mirrors COMMANDS in apps/desktop-shell/build.rs. */
export interface Commands {
  system_status: Command<None, SystemStatus>;
  link_open: Command<{ url: string }, null>;
  notice_state: Command<None, boolean | null>;
  notice_test: Command<None, null>;
  notice_settings_open: Command<None, null>;
  update_check: Command<None, string | null>;
  update_install: Command<None, null>;
  settings_get: Command<None, AppSettings>;
  settings_update: Command<{ patch: SettingsPatch }, AppSettings>;
  settings_reset: Command<None, AppSettings>;
  autostart_get: Command<None, boolean>;
  autostart_set: Command<{ on: boolean }, null>;

  accounts_list: Command<None, AccountInfo[]>;
  account_suggest: Command<
    { email: string; provider: Provider | null; protocol: Protocol | null },
    AccountSuggestion
  >;
  account_check_new: Command<
    { config: AccountConfig; proof: SignInProof; outgoingPassword: string | null },
    ConnectionResult
  >;
  account_add: Command<
    {
      config: AccountConfig;
      proof: SignInProof;
      outgoingPassword: string | null;
      displayName: string;
    },
    AccountInfo
  >;
  account_update: Command<
    Id & { config: AccountConfig; proof: SignInProof | null; outgoingPassword: string | null },
    null
  >;
  account_check: Command<Id, ConnectionResult>;
  account_remove: Command<Id, null>;
  account_make_default: Command<Id, null>;
  identity_save: Command<{ identity: Identity }, Identity>;
  identity_delete: Command<Id, null>;
  sign_in_start: Command<{ provider: Provider; email: string }, string>;
  sign_in_finish: Command<{ signInId: string }, null>;
  sign_in_cancel: Command<None, null>;
  sync_now: Command<{ account: string | null }, null>;

  mailboxes_list: Command<None, Mailbox[]>;
  mailbox_create: Command<{ account: string; name: string }, null>;
  mailbox_rename: Command<Id & { name: string }, null>;
  mailbox_delete: Command<Id, null>;
  mailbox_mark_read: Command<Id, number>;
  mailbox_empty: Command<Id, number>;
  messages_list: Command<{ request: ListRequest }, MessagePage>;
  conversation_get: Command<Id, MessageSummary[]>;
  message_open: Command<Id, OpenMessage>;
  message_fetch: Command<Id, null>;
  message_headers: Command<Id, string>;
  message_save: Command<Id, boolean>;
  messages_act: Command<
    { ids: string[]; action: MessageAction; from: string | null },
    ActionResult
  >;
  attachment_save: Command<Id, boolean>;
  attachments_save: Command<{ ids: string[] }, boolean>;
  sender_trust: Command<{ email: string; trusted: boolean }, null>;
  senders_trusted: Command<None, string[]>;

  labels_list: Command<None, Label[]>;
  label_create: Command<{ name: string }, Label>;
  label_rename: Command<Id & { name: string }, null>;
  label_delete: Command<Id, null>;
  rules_list: Command<None, Rule[]>;
  rule_save: Command<{ rule: Rule }, null>;
  rule_delete: Command<Id, null>;
  contacts_list: Command<{ search: string }, Contact[]>;
  contact_save: Command<{ contact: Contact }, null>;
  contact_delete: Command<Id, null>;
  addresses_suggest: Command<{ typed: string }, Address[]>;

  draft_create: Command<
    { kind: ComposeKind; source: string | null; account: string | null; when: string },
    Draft
  >;
  drafts_list: Command<None, Draft[]>;
  draft_get: Command<Id, Draft>;
  draft_save: Command<Id & { content: DraftContent }, Draft>;
  draft_attach: Command<Id, Draft>;
  draft_attach_dropped: Command<Id, Draft>;
  draft_detach: Command<Id & { attachment: string }, Draft>;
  draft_delete: Command<Id, null>;
  draft_send: Command<Id & { sendAt: number | null }, null>;
  draft_unsend: Command<Id, Draft>;

  follow_ups_list: Command<None, FollowUps>;
  follow_ups_of: Command<{ message: string }, FollowUp[]>;
  follow_up_set: Command<
    { message: string; kind: FollowUpKind; dueAt: number; note: string },
    null
  >;
  follow_up_resolve: Command<Id & { done: boolean }, null>;
  follow_up_reschedule: Command<Id & { dueAt: number }, null>;
  follow_up_delete: Command<Id, null>;
  follow_up_dismiss: Command<{ message: string; kind: FollowUpKind }, null>;
  follow_up_suggestions: Command<None, FollowUpSuggestion[]>;

  timeline_list: Command<{ request: TimelineRequest }, TimelineEntry[]>;
  priority_unread: Command<None, number>;
  inbox_kinds: Command<None, InboxKind[]>;
  mail_statistics: Command<{ request: StatisticsRequest }, MailStatistics>;
  newsletters_list: Command<None, Newsletter[]>;
  newsletter_links: Command<{ sender: string }, string[]>;
  newsletter_clean_up: Command<{ sender: string; how: CleanUp }, ActionResult>;
  attachments_list: Command<{ request: AttachmentRequest }, AttachmentEntry[]>;
  attachment_preview: Command<Id, AttachmentPreview>;
  people_list: Command<{ search: string }, PersonSummary[]>;
  person_get: Command<{ email: string }, PersonProfile>;
  sender_preferences_list: Command<None, SenderPreference[]>;
  sender_preference_save: Command<{ preference: SenderPreference }, null>;
  rules_order: Command<{ ids: string[] }, null>;
  rule_preview: Command<{ rule: Rule }, RulePreview>;
  rule_runs: Command<{ rule: string | null }, RuleRun[]>;
  account_diagnostics: Command<Id, AccountDiagnostics>;

  assistant_status: Command<None, AssistantStatus>;
  assistant_key_set: Command<{ key: string | null }, null>;
  assistant_models: Command<None, string[]>;
  assistant_ask: Command<{ task: AssistantTask }, AssistantAnswer>;
  assistant_chat: Command<{ turns: ChatTurn[]; abilities: string }, AssistantAnswer>;
  assistant_read: Command<Id, string>;

  keys_list: Command<None, KeyInfo[]>;
  key_generate: Command<{ identity: string }, null>;
  key_import: Command<{ passphrase: string }, boolean>;
  key_export: Command<{ fingerprint: string; private: boolean }, boolean>;
  key_delete: Command<{ fingerprint: string }, null>;

  storage_report: Command<None, StorageReport>;
  refused_clear: Command<None, null>;
  integrity_check: Command<None, string[]>;
  backup_create: Command<{ name: string }, boolean>;
  backup_restore: Command<None, boolean>;
}

interface Events {
  'settings:updated': SettingsUpdated;
  'core:event': CoreEvent;
}

const EVENT_VERSION = 2;

const commandErrorSchema = z.object({
  code: z.enum([
    'validation',
    'notFound',
    'busy',
    'storage',
    'network',
    'auth',
    'server',
    'credentials',
    'crypto',
    'unavailable',
  ]),
  message: z.string(),
}) satisfies z.ZodType<CommandError>;

export class BridgeError extends Error {
  override readonly name = 'BridgeError';
  readonly code: CommandError['code'] | 'bridge';

  constructor(code: BridgeError['code'], message: string, cause: unknown) {
    super(message, { cause });
    this.code = code;
  }
}

/** Calls a Rust command. Always rejects with a {@link BridgeError} whose message can be shown. */
export async function call<Name extends keyof Commands>(
  name: Name,
  ...[args]: Commands[Name]['args'] extends undefined ? [] : [Commands[Name]['args']]
): Promise<Commands[Name]['result']> {
  try {
    return await invoke<Commands[Name]['result']>(name, args);
  } catch (cause) {
    const known = commandErrorSchema.safeParse(cause);
    if (known.success) throw new BridgeError(known.data.code, known.data.message, cause);
    console.error(`Command ${name} failed`, cause);
    throw new BridgeError('bridge', 'The VELORA core did not respond as expected.', cause);
  }
}

/** Subscribes to a Rust event. Payloads from an unknown version are ignored. */
export function subscribe<Name extends keyof Events>(
  name: Name,
  handler: (payload: Events[Name]) => void,
): Promise<UnlistenFn> {
  return listen<Events[Name]>(name, ({ payload }) => {
    if (payload.version === EVENT_VERSION) handler(payload);
    else console.warn(`Ignored ${name} with version ${payload.version}`);
  });
}

/** Where the isolated message frame finds a message. Served by `message_frame.rs`. */
export const messageFrameUrl = (
  id: string,
  { images, dark }: { images: boolean; dark: boolean },
) => {
  const asked = [images && 'images=1', dark && 'dark=1'].filter(Boolean).join('&');
  return `${convertFileSrc('', 'velora-mail')}${encodeURIComponent(id)}/body${asked && `?${asked}`}`;
};

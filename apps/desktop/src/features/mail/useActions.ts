import { useQuery, useQueryClient, type InfiniteData } from '@tanstack/react-query';
import { useNavigation } from '@/app/router/navigation';
import { attempt } from '@/lib/api/attempt';
import { FOLLOW_UPS, MAIL, accountsQuery, messagesQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { plural, whenTime } from '@/lib/utilities/format';
import { useToasts } from '@/stores/toasts';
import type { MailView } from '@/types/generated/MailView';
import type { MessageAction } from '@/types/generated/MessageAction';
import type { MessagePage } from '@/types/generated/MessagePage';
import type { MessageSummary } from '@/types/generated/MessageSummary';
import type { SenderPreference } from '@/types/generated/SenderPreference';
import { useKept } from './keptMessage';
import { moveBack } from './undo';
import { usePatchRows } from './useMessages';

/** Everything that can be done to messages, shared by toolbars, menus and the keyboard. */
export function useActions() {
  const client = useQueryClient();
  const patchRows = usePatchRows();
  const { data: accounts = [] } = useQuery(accountsQuery);
  const { show } = useToasts.getState();

  const own = new Set(
    accounts.flatMap((info) => info.identities.map(({ email }) => email.toLowerCase())),
  );
  const isOwn = (message: MessageSummary) => own.has(message.from.email.toLowerCase());

  const act = (ids: string[], action: MessageAction) => {
    const { view, screen } = useNavigation.getState();
    const from = screen !== 'home' && view.kind === 'mailbox' ? view.mailboxId : null;
    return attempt(call('messages_act', { ids, action, from }));
  };

  const flag = async (ids: string[], action: MessageAction, change: Partial<MessageSummary>) => {
    patchRows(new Set(ids), change);
    await act(ids, action);
    await refresh(client, ...MAIL);
  };

  /** For actions after which messages usually leave the list: opens the next one. */
  const leave = async (
    ids: string[],
    action: MessageAction,
    done: string,
    options: { undo?: MessageAction } = {},
  ) => {
    const navigation = useNavigation.getState();
    const rows = visibleRows(client.getQueryData<InfiniteData<MessagePage>>(listKey()));
    const gone = new Set(ids);
    const index = rows.findIndex((row) => row.id === navigation.messageId);
    const rest = (row: MessageSummary) => !gone.has(row.id);
    const next =
      rows.slice(index + 1).find(rest) ?? rows.slice(0, Math.max(index, 0)).findLast(rest);

    const result = await act(ids, action);
    if (!result) return;
    navigation.select([]);
    if (navigation.messageId && gone.has(navigation.messageId)) {
      // In a narrow window the list takes the place of the message.
      const split = window.matchMedia('(min-width: 900px)').matches;
      navigation.openMessage(split && index !== -1 && next ? next.id : null);
      if (split && index !== -1 && next) useKept.setState({ message: next });
    }
    await refresh(client, ...MAIL);

    const undo = async () => {
      if (options.undo) await act(ids, options.undo);
      await moveBack(client, result);
    };
    const message =
      ids.length === 1 ? `${done}.` : `${plural(ids.length, 'message')}: ${done.toLowerCase()}.`;
    const undoable = options.undo !== undefined || result.undo.length > 0;
    show(message, undoable ? { action: { label: 'Undo', run: () => void undo() } } : {});
  };

  const open = (message: MessageSummary) => {
    useKept.setState({ message });
    useNavigation.getState().openMessage(message.id);
    if (!message.read) void flag([message.id], { type: 'read', on: true }, { read: true });
  };

  return {
    open,
    isOwn,
    /** Opens a message from another screen, within a list that it belongs to. */
    show: (message: MessageSummary, view: MailView) => {
      useNavigation.getState().openView(view);
      open(message);
    },
    /** The same when only the id is known, such as from a file or the timeline. */
    showId: async (id: string) => {
      const found = await attempt(call('message_open', { id }));
      if (!found) return;
      useNavigation.getState().openView(viewOf(found.detail));
      open(found.detail);
    },
    read: (ids: string[], on: boolean) => flag(ids, { type: 'read', on }, { read: on }),
    star: (ids: string[], on: boolean) => flag(ids, { type: 'star', on }, { starred: on }),
    archive: (ids: string[]) => leave(ids, { type: 'archive' }, 'Archived'),
    trash: (ids: string[]) => leave(ids, { type: 'trash' }, 'Moved to trash'),
    junk: (ids: string[]) => leave(ids, { type: 'junk' }, 'Marked as spam'),
    toInbox: (ids: string[]) => leave(ids, { type: 'inbox' }, 'Moved to inbox'),
    move: (ids: string[], mailboxId: string, name: string) =>
      leave(ids, { type: 'move', mailboxId }, `Moved to ${name}`),
    snooze: (ids: string[], until: number | null) =>
      until === null
        ? leave(ids, { type: 'snooze', until }, 'Returned to its mailbox')
        : leave(ids, { type: 'snooze', until }, `Snoozed until ${whenTime(new Date(until))}`, {
            undo: { type: 'snooze', until: null },
          }),
    deleteForever: (ids: string[]) => leave(ids, { type: 'deleteForever' }, 'Deleted'),
    label: async (ids: string[], labelId: string, on: boolean) => {
      await act(ids, { type: 'label', labelId, on });
      await refresh(client, ...MAIL);
    },
    /** Reminds the person to answer, or that nobody has answered them. */
    remind: async (messages: MessageSummary[], dueAt: number, note = '') => {
      for (const message of messages) {
        const kind = isOwn(message) ? 'reply' : 'respond';
        const set = call('follow_up_set', { message: message.id, kind, dueAt, note });
        if ((await attempt(set)) === undefined) return;
      }
      await refresh(client, ...FOLLOW_UPS);
      show(`You will be reminded ${whenTime(new Date(dueAt))}.`);
    },
    /** Decides how mail from a sender is sorted, now and later. */
    prefer: async (preference: SenderPreference, done: string) => {
      const saved = await attempt(call('sender_preference_save', { preference }));
      if (saved === undefined) return;
      await refresh(client, ...MAIL);
      show(done);
    },
  };
}

export type Actions = ReturnType<typeof useActions>;

/** A list that certainly holds this message. */
const viewOf = ({ mailboxIds }: MessageSummary): MailView =>
  mailboxIds[0]
    ? { kind: 'mailbox', mailboxId: mailboxIds[0] }
    : { kind: 'everything', accountId: null };

function listKey() {
  const { view, filter, query } = useNavigation.getState();
  return messagesQuery(view, filter, query.trim()).queryKey;
}

const visibleRows = (data: InfiniteData<MessagePage> | undefined) =>
  data?.pages.flatMap((page) => page.messages) ?? [];

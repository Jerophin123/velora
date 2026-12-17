import { useQuery, useQueryClient } from '@tanstack/react-query';
import {
  Archive,
  ArrowLeft,
  ChevronDown,
  ChevronUp,
  Ellipsis,
  Forward,
  Expand,
  Inbox,
  Mail,
  MailOpen,
  OctagonAlert,
  Minimize2,
  Reply,
  ReplyAll,
  Star,
  Trash2,
} from 'lucide-react';
import { useEffect, useRef, useState, type ReactNode } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorState } from '@/components/feedback/ErrorState';
import { IconButton } from '@/components/ui/IconButton';
import { MenuItem, MenuLine } from '@/components/ui/Menu';
import { MenuButton } from '@/components/ui/MenuButton';
import { AssistantMenu, AssistantPanel } from '@/features/assistant/AssistantPanel';
import { useAssistant } from '@/features/assistant/useAssistant';
import { useCompose } from '@/features/compose/composeStore';
import { DeleteForever } from '@/features/inbox/DeleteForever';
import { ActionMenus, type OpenMenu } from '@/features/mail/ActionMenus';
import type { Actions } from '@/features/mail/useActions';
import { useSettings } from '@/features/settings/useSettings';
import { keyLabel, useKeys } from '@/features/shortcuts/shortcuts';
import { attempt, messageOf } from '@/lib/api/attempt';
import { messageQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { useToasts } from '@/stores/toasts';
import type { MailboxRole } from '@/types/generated/MailboxRole';
import type { MessageDetail } from '@/types/generated/MessageDetail';
import { HeadersDialog } from './HeadersDialog';
import { MessageBody } from './MessageBody';
import { MessageHeader } from './MessageHeader';

interface MessageReaderProps {
  id: string;
  actions: Actions;
  /** The special use of the mailbox on screen. */
  role: MailboxRole | null;
  position: { index: number; total: number; more: boolean; step: (offset: number) => void };
  showBack: boolean;
  menu: OpenMenu;
  onMenu: (menu: OpenMenu) => void;
}

export function MessageReader(props: MessageReaderProps) {
  const { data, error, refetch } = useQuery(messageQuery(props.id));
  if (error) {
    const gone = 'code' in error && error.code === 'notFound';
    return (
      <section aria-label="Message" className="flex min-w-0 flex-1">
        {gone ? (
          <EmptyState icon={MailOpen} title="This message is no longer here">
            It was moved or deleted on another device.
          </EmptyState>
        ) : (
          <div className="m-auto p-8">
            <ErrorState
              title="This message could not be opened"
              message={error.message}
              onRetry={() => void refetch()}
            />
          </div>
        )}
      </section>
    );
  }
  // Reading from the local database takes a frame or two.
  if (!data) return <section aria-label="Message" aria-busy className="min-w-0 flex-1" />;
  return <Opened {...props} message={data.detail} showRemote={data.showRemote} />;
}

function Opened(props: MessageReaderProps & { message: MessageDetail; showRemote: boolean }) {
  const { message } = props;
  const fetching = useBody(message);
  const [remoteOnce, setRemoteOnce] = useState(false);
  const [plain, setPlain] = useState(false);
  const [showHeaders, setShowHeaders] = useState(false);
  const [replying, setReplying] = useState(false);
  const { assistant: mode } = useSettings();
  const assistant = useAssistant();
  const asking = { messageId: message.id, assistant, replying, onReplying: setReplying };

  return (
    <article aria-label={message.subject || 'No subject'} className="flex min-w-0 flex-1 flex-col">
      <Toolbar
        {...props}
        plain={plain}
        onPlain={setPlain}
        onShowHeaders={() => setShowHeaders(true)}
        assistant={
          mode !== 'off' && !message.crypto?.encrypted ? <AssistantMenu {...asking} /> : null
        }
      />
      {mode !== 'off' && <AssistantPanel {...asking} />}
      <MessageHeader
        message={message}
        actions={props.actions}
        remoteBlocked={message.hasRemoteContent && !props.showRemote && !remoteOnce && !plain}
        onShowRemote={() => setRemoteOnce(true)}
      />
      <MessageBody
        message={message}
        images={props.showRemote || remoteOnce}
        plain={plain}
        fetching={fetching}
      />
      {showHeaders && <HeadersDialog id={message.id} onClose={() => setShowHeaders(false)} />}
    </article>
  );
}

export interface Fetching {
  error: string | null;
  retry: () => void;
}

/** Downloads the content of older messages when they are opened. */
function useBody(message: MessageDetail): Fetching {
  const client = useQueryClient();
  const [error, setError] = useState<string | null>(null);
  const [tries, setTries] = useState(0);
  const missing = message.body === 'missing';
  const running = useRef(-1);
  useEffect(() => {
    if (!missing || running.current === tries) return;
    running.current = tries;
    call('message_fetch', { id: message.id }).then(
      () => refresh(client, 'message'),
      (cause: unknown) => setError(messageOf(cause)),
    );
  }, [client, message.id, missing, tries]);
  return {
    error,
    retry: () => {
      setError(null);
      setTries(tries + 1);
    },
  };
}

interface ToolbarProps extends MessageReaderProps {
  message: MessageDetail;
  plain: boolean;
  onPlain: (plain: boolean) => void;
  onShowHeaders: () => void;
  assistant: ReactNode;
}

function Toolbar({
  message,
  actions,
  role,
  position,
  showBack,
  menu,
  onMenu,
  ...props
}: ToolbarProps) {
  const start = useCompose((state) => state.start);
  const { openMessage, reading, setReading } = useNavigation();
  const keys = useKeys();
  const ids = [message.id];
  const { index, total, more, step } = position;
  const save = async (work: Promise<boolean>) => {
    if (await attempt(work)) useToasts.getState().show('Saved.');
  };

  return (
    <div
      role="toolbar"
      aria-label="Message actions"
      className="flex shrink-0 flex-wrap items-center gap-0.5 border-b border-line px-3 py-2"
    >
      {showBack && !reading && (
        <IconButton
          icon={ArrowLeft}
          label="Back to list"
          shortcut="Esc"
          onClick={() => openMessage(null)}
        />
      )}
      {role === 'trash' || role === 'junk' || role === 'archive' ? (
        <IconButton
          icon={Inbox}
          label={role === 'junk' ? 'Not spam' : 'Move to inbox'}
          onClick={() => void actions.toInbox(ids)}
        />
      ) : (
        <IconButton
          icon={Archive}
          label="Archive"
          shortcut={keyLabel(keys.archive)}
          onClick={() => void actions.archive(ids)}
        />
      )}
      {role === 'trash' ? (
        <DeleteForever ids={ids} actions={actions} />
      ) : (
        <IconButton
          icon={Trash2}
          label="Move to trash"
          shortcut={keyLabel(keys.trash)}
          onClick={() => void actions.trash(ids)}
        />
      )}
      <IconButton
        icon={message.read ? Mail : MailOpen}
        label={message.read ? 'Mark unread' : 'Mark read'}
        shortcut={keyLabel(keys.read)}
        onClick={() => void actions.read(ids, !message.read)}
      />
      <IconButton
        icon={Star}
        label={message.starred ? 'Remove star' : 'Star'}
        shortcut={keyLabel(keys.star)}
        filled={message.starred}
        className={message.starred ? 'text-accent!' : ''}
        onClick={() => void actions.star(ids, !message.starred)}
      />
      <ActionMenus messages={[message]} actions={actions} open={menu} onOpen={onMenu} />
      {props.assistant}
      <MenuButton icon={Ellipsis} label="More">
        {(close) => {
          const then = (run: () => void) => () => {
            close();
            run();
          };
          return (
            <>
              {role !== 'junk' && (
                <MenuItem icon={OctagonAlert} onSelect={then(() => void actions.junk(ids))}>
                  Mark as spam
                </MenuItem>
              )}
              {message.hasHtml && message.text && (
                <MenuItem checked={props.plain} onSelect={then(() => props.onPlain(!props.plain))}>
                  Show as plain text
                </MenuItem>
              )}
              <MenuLine />
              <MenuItem onSelect={then(props.onShowHeaders)}>Show headers</MenuItem>
              <MenuItem onSelect={then(() => void save(call('message_save', { id: message.id })))}>
                Save message…
              </MenuItem>
            </>
          );
        }}
      </MenuButton>

      <span className="ml-auto flex items-center gap-0.5">
        <IconButton
          icon={reading ? Minimize2 : Expand}
          label={reading ? 'Show everything again' : 'Read without distractions'}
          shortcut={keyLabel(keys.reading)}
          onClick={() => setReading(!reading)}
        />
        <IconButton
          icon={Reply}
          label="Reply"
          shortcut={keyLabel(keys.reply)}
          onClick={() => void start('reply', message.id)}
        />
        <IconButton
          icon={ReplyAll}
          label="Reply to all"
          shortcut={keyLabel(keys.replyAll)}
          onClick={() => void start('replyAll', message.id)}
        />
        <IconButton
          icon={Forward}
          label="Forward"
          shortcut={keyLabel(keys.forward)}
          onClick={() => void start('forward', message.id)}
        />
        {index !== -1 && (
          <>
            <span className="mx-2 text-small whitespace-nowrap text-ink-faint tabular-nums">
              {index + 1} of {total}
              {more && '+'}
            </span>
            <IconButton
              icon={ChevronUp}
              label="Previous"
              shortcut={keyLabel(keys.previous)}
              disabled={index === 0}
              onClick={() => step(-1)}
            />
            <IconButton
              icon={ChevronDown}
              label="Next"
              shortcut={keyLabel(keys.next)}
              disabled={index === total - 1}
              onClick={() => step(1)}
            />
          </>
        )}
      </span>
    </div>
  );
}

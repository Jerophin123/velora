import { useQuery, useQueryClient } from '@tanstack/react-query';
import {
  BadgeCheck,
  ChevronRight,
  CircleHelp,
  Eye,
  File,
  ImageOff,
  LockKeyhole,
  LockKeyholeOpen,
  ShieldAlert,
} from 'lucide-react';
import { useState } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { Banner, TextButton } from '@/components/ui/Banner';
import { IconButton } from '@/components/ui/IconButton';
import { mayPreview, PreviewDialog, saveAttachments } from '@/features/attachments/preview';
import type { Actions } from '@/features/mail/useActions';
import { attempt } from '@/lib/api/attempt';
import { conversationQuery, labelsQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { fileSize, fullTime, nameOf, people, plural, shortTime } from '@/lib/utilities/format';
import type { Address } from '@/types/generated/Address';
import type { Attachment } from '@/types/generated/Attachment';
import type { CryptoStatus } from '@/types/generated/CryptoStatus';
import type { MessageDetail } from '@/types/generated/MessageDetail';
import { MessageFacts, MessageInsights, SpamNotice } from './MessageFacts';

interface MessageHeaderProps {
  message: MessageDetail;
  actions: Actions;
  remoteBlocked: boolean;
  onShowRemote: () => void;
}

export function MessageHeader(props: MessageHeaderProps) {
  const { message, actions, remoteBlocked, onShowRemote } = props;
  const client = useQueryClient();
  const { data: labels = [] } = useQuery(labelsQuery);
  const [details, setDetails] = useState(false);
  const date = new Date(message.receivedAt);
  const names = message.labels.flatMap((id) => labels.find((label) => label.id === id) ?? []);
  const files = message.attachments.filter((file) => !file.inline);

  return (
    <div className="flex max-h-[55%] shrink-0 flex-col gap-3 overflow-y-auto border-b border-line px-7 pt-5 pb-4">
      <div>
        <h1 className="selectable text-title font-semibold text-balance wrap-anywhere">
          {message.subject || 'No subject'}
        </h1>
        {names.length > 0 && (
          <ul aria-label="Labels" className="mt-1.5 flex flex-wrap gap-1.5">
            {names.map((label) => (
              <li
                key={label.id}
                className="rounded-full bg-accent-soft px-2 py-0.5 text-small text-accent"
              >
                {label.name}
              </li>
            ))}
          </ul>
        )}
      </div>
      <header className="selectable flex items-start gap-3">
        <span
          aria-hidden
          className="grid size-9 shrink-0 place-items-center rounded-full bg-accent-soft font-semibold text-accent uppercase"
        >
          {nameOf(message.from).charAt(0)}
        </span>
        <div className="min-w-0 flex-1">
          <div className="flex flex-wrap items-baseline gap-x-2">
            <span className="font-semibold">{nameOf(message.from)}</span>
            {message.from.name && (
              // Always shown, because a name can claim anything.
              <span className="truncate text-small text-ink-faint">{message.from.email}</span>
            )}
            <time
              dateTime={date.toISOString()}
              title={fullTime(date)}
              className="ml-auto text-small text-ink-faint"
            >
              {shortTime(date, new Date())}
            </time>
          </div>
          <button
            type="button"
            aria-expanded={details}
            onClick={() => setDetails(!details)}
            className="flex max-w-full items-center gap-1 text-left text-small text-ink-soft"
          >
            <span className="truncate">
              {message.to.length > 0
                ? `To ${people([...message.to, ...message.cc])}`
                : 'No recipients'}
            </span>
            <ChevronRight
              size={13}
              aria-hidden
              className={details ? 'shrink-0 rotate-90' : 'shrink-0'}
            />
          </button>
          {details && (
            <dl className="mt-1.5 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-small">
              <Detail name="From" list={[message.from]} />
              <Detail name="To" list={message.to} />
              <Detail name="Cc" list={message.cc} />
              <Detail name="Bcc" list={message.bcc} />
              <Detail name="Reply to" list={message.replyTo} />
              <dt className="text-ink-faint">Date</dt>
              <dd>{fullTime(date)}</dd>
            </dl>
          )}
        </div>
      </header>

      <SpamNotice message={message} actions={actions} />
      <MessageFacts message={message} actions={actions} />
      <MessageInsights message={message} actions={actions} />
      {message.threadCount > 1 && <Conversation message={message} />}
      {message.crypto && <Protection crypto={message.crypto} />}
      {remoteBlocked && (
        <Banner
          icon={ImageOff}
          actions={
            <>
              <TextButton onClick={onShowRemote}>Show images</TextButton>
              {!message.crypto?.encrypted && (
                <TextButton
                  onClick={() => {
                    onShowRemote();
                    const { email } = message.from;
                    void attempt(call('sender_trust', { email, trusted: true })).then(() =>
                      refresh(client, 'message', 'trusted'),
                    );
                  }}
                >
                  Always for this sender
                </TextButton>
              )}
            </>
          }
        >
          Images on other servers are blocked. Loading them can tell the sender that you read this.
        </Banner>
      )}
      {files.length > 0 && <Attachments files={files} />}
    </div>
  );
}

function Detail({ name, list }: { name: string; list: Address[] }) {
  if (list.length === 0) return null;
  return (
    <>
      <dt className="text-ink-faint">{name}</dt>
      <dd className="wrap-anywhere">
        {list.map((a) => (a.name ? `${a.name} <${a.email}>` : a.email)).join(', ')}
      </dd>
    </>
  );
}

/** The other messages of a conversation, oldest first. */
function Conversation({ message }: { message: MessageDetail }) {
  const { data = [] } = useQuery(conversationQuery(message.id));
  const openMessage = useNavigation((state) => state.openMessage);
  const now = new Date();
  return (
    // A short conversation is shown at once, a long one only when asked for.
    <details className="text-small" open={message.threadCount <= 4}>
      <summary className="w-fit rounded-control font-medium text-accent">
        {plural(message.threadCount, 'message')} in this conversation
      </summary>
      <ol aria-label="Conversation" className="mt-1.5 flex flex-col">
        {data.map((row) => (
          <li key={row.id}>
            <button
              type="button"
              aria-current={row.id === message.id || undefined}
              onClick={() => openMessage(row.id)}
              className="flex w-full items-baseline gap-3 rounded-control px-2 py-1 text-left hover:bg-hover aria-[current]:bg-selected"
            >
              <span className={row.read ? 'shrink-0' : 'shrink-0 font-semibold'}>
                {nameOf(row.from)}
              </span>
              <span className="truncate text-ink-faint">{row.preview}</span>
              <span className="ml-auto shrink-0 text-ink-faint tabular-nums">
                {shortTime(new Date(row.receivedAt), now)}
              </span>
            </button>
          </li>
        ))}
      </ol>
    </details>
  );
}

/** Says exactly what is known about encryption and the signature, and nothing more. */
function Protection({ crypto }: { crypto: CryptoStatus }) {
  const { signature } = crypto;
  return (
    <>
      {crypto.encrypted &&
        (crypto.decryptionError ? (
          <Banner icon={LockKeyhole} tone="danger">
            This message is encrypted and could not be opened. {crypto.decryptionError}
          </Banner>
        ) : (
          <Banner icon={LockKeyholeOpen}>This message was encrypted. VELORA opened it here.</Banner>
        ))}
      {signature?.state === 'valid' && (
        <Banner icon={BadgeCheck}>
          Signed with the key of {signature.signer}, and unchanged since.
        </Banner>
      )}
      {signature?.state === 'untrusted' && (
        <Banner icon={ShieldAlert} tone="danger">
          The signature of {signature.signer} does not prove who sent this. {signature.reason}
        </Banner>
      )}
      {signature?.state === 'unknownKey' && (
        <Banner icon={CircleHelp}>
          Signed with a key that you do not have ({signature.keyId}), so it cannot be checked.
        </Banner>
      )}
      {signature?.state === 'invalid' && (
        <Banner icon={ShieldAlert} tone="danger">
          The signature is not valid. The message may have been changed. {signature.reason}
        </Banner>
      )}
    </>
  );
}

function Attachments({ files }: { files: Attachment[] }) {
  const [shown, setShown] = useState<Attachment | null>(null);
  return (
    <div className="flex flex-wrap items-center gap-2">
      <ul aria-label="Attachments" className="contents">
        {files.map((file) => (
          <li
            key={file.id}
            className="flex min-w-0 items-center rounded-control border border-line-strong"
          >
            <button
              type="button"
              aria-label={`Save ${file.name}, ${fileSize(file.size)}`}
              onClick={() => void saveAttachments([file.id])}
              className="flex h-8 max-w-[280px] items-center gap-2 rounded-control px-2.5 text-small hover:bg-hover"
            >
              <File size={15} strokeWidth={1.5} className="shrink-0 text-ink-faint" aria-hidden />
              <span className="truncate">{file.name}</span>
              <span className="shrink-0 text-ink-faint">{fileSize(file.size)}</span>
            </button>
            {mayPreview(file.name) && (
              <IconButton
                icon={Eye}
                label={`Look at ${file.name}`}
                onClick={() => setShown(file)}
              />
            )}
          </li>
        ))}
      </ul>
      {files.length > 1 && (
        <TextButton onClick={() => void saveAttachments(files.map((file) => file.id))}>
          Save all
        </TextButton>
      )}
      {shown && <PreviewDialog id={shown.id} name={shown.name} onClose={() => setShown(null)} />}
    </div>
  );
}

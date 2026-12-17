import { useMemo } from 'react';
import { ErrorState } from '@/components/feedback/ErrorState';
import { Handoff, TextSkeleton } from '@/components/feedback/Handoff';
import { useSettings } from '@/features/settings/useSettings';
import { attempt } from '@/lib/api/attempt';
import { call, messageFrameUrl } from '@/lib/tauri/bridge';
import type { MessageDetail } from '@/types/generated/MessageDetail';
import type { Fetching } from './MessageReader';

interface MessageBodyProps {
  message: MessageDetail;
  images: boolean;
  plain: boolean;
  fetching: Fetching;
}

export function MessageBody(props: MessageBodyProps) {
  const pending = props.message.body === 'missing' && !props.fetching.error;
  return (
    <Handoff pending={pending} skeleton={<TextSkeleton />}>
      <Content {...props} />
    </Handoff>
  );
}

const SIZES = {
  small: 'text-base',
  normal: 'text-read',
  large: 'text-[18px] leading-[30px]',
} as const;

function Content({ message, images, plain, fetching }: MessageBodyProps) {
  const { readingSize } = useSettings();
  if (message.crypto?.encrypted && message.crypto.decryptionError) return null;
  if (message.body === 'missing') {
    return fetching.error ? (
      <div className="m-auto p-8">
        <ErrorState
          title="This message could not be downloaded"
          message={fetching.error}
          onRetry={fetching.retry}
        />
      </div>
    ) : (
      <p role="status" className="sr-only">
        Downloading this message
      </p>
    );
  }
  if (message.hasHtml && !plain) {
    return (
      // Isolated: its own origin, no scripts, no way to call VELORA. See docs/security.
      <iframe
        // The core sets the size of the text, so another size needs a new document.
        key={readingSize}
        title="Message text"
        src={messageFrameUrl(message.id, images)}
        sandbox="allow-popups allow-popups-to-escape-sandbox"
        referrerPolicy="no-referrer"
        className="min-h-0 w-full flex-1 bg-[#ffffff]"
      />
    );
  }
  return (
    <div
      tabIndex={0}
      aria-label="Message text"
      role="region"
      className="min-h-0 flex-1 overflow-y-auto"
    >
      <div
        className={`selectable mx-auto max-w-[720px] px-7 pt-5 pb-12 wrap-anywhere whitespace-pre-wrap ${SIZES[readingSize]}`}
      >
        {message.text.trim() ? (
          <PlainText text={message.text} />
        ) : (
          <p className="text-ink-faint">This message has no text.</p>
        )}
      </div>
    </div>
  );
}

const LINK = /(https?:\/\/[^\s<>"]+[^\s<>".,;:!?)\]}']|[\w.+-]+@[\w-]+(?:\.[\w-]+)+)/g;

/** Text with working links. Long quotes of earlier messages are folded away. */
function PlainText({ text }: { text: string }) {
  const blocks = useMemo(() => splitQuotes(text), [text]);
  return blocks.map((block, index) =>
    block.quoted ? (
      <details key={index} className="my-2 text-ink-soft" open={block.text.length < 400}>
        <summary className="w-fit rounded-control px-1 text-small text-ink-faint">
          Quoted text
        </summary>
        <div className="border-l-2 border-line-strong pl-3">
          <Linked text={block.text} />
        </div>
      </details>
    ) : (
      <Linked key={index} text={block.text} />
    ),
  );
}

function Linked({ text }: { text: string }) {
  return text.split(LINK).map((part, index) =>
    index % 2 === 1 ? (
      <button
        key={index}
        type="button"
        onClick={() =>
          void attempt(call('link_open', { url: part.includes('://') ? part : `mailto:${part}` }))
        }
        className="inline text-left text-accent underline underline-offset-2 select-text wrap-anywhere"
      >
        {part}
      </button>
    ) : (
      part
    ),
  );
}

export function splitQuotes(text: string): { quoted: boolean; text: string }[] {
  const blocks: { quoted: boolean; text: string }[] = [];
  for (const line of text.split('\n')) {
    const quoted = line.startsWith('>');
    const clean = quoted ? line.replace(/^> ?/, '') : line;
    const last = blocks.at(-1);
    if (last?.quoted === quoted) last.text += `\n${clean}`;
    else blocks.push({ quoted, text: clean });
  }
  return blocks;
}

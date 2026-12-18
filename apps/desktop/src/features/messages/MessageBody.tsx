import { ImageOff } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import { ErrorState } from '@/components/feedback/ErrorState';
import { Handoff, TextSkeleton } from '@/components/feedback/Handoff';
import { TextButton } from '@/components/ui/Banner';
import { useSettings } from '@/features/settings/useSettings';
import { attempt } from '@/lib/api/attempt';
import { call, messageFrameUrl } from '@/lib/tauri/bridge';
import type { MessageDetail } from '@/types/generated/MessageDetail';
import type { Fetching } from './MessageReader';

interface MessageBodyProps {
  message: MessageDetail;
  images: boolean;
  plain: boolean;
  dark: boolean;
  remoteBlocked: boolean;
  onShowRemote: () => void;
  fetching: Fetching;
}

export function MessageBody(props: MessageBodyProps) {
  const pending = props.message.body === 'missing' && !props.fetching.error;
  return (
    <Handoff pending={pending} skeleton={<Downloading />}>
      <Content {...props} />
    </Handoff>
  );
}

function Downloading() {
  return (
    <>
      <p className="mx-auto max-w-[720px] px-7 pt-6 text-small text-ink-soft">
        Downloading this message…
      </p>
      <TextSkeleton />
    </>
  );
}

const SIZES = {
  small: 'text-base',
  normal: 'text-read',
  large: 'text-[18px] leading-[30px]',
} as const;

function Content(props: MessageBodyProps) {
  const { message, images, plain, dark, fetching } = props;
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
    // Nothing but pictures that are not loaded would look like an empty message.
    if (props.remoteBlocked && !message.preview.trim() && !message.text.trim()) {
      return (
        <div className="m-auto flex flex-col items-center gap-2 p-8 text-center">
          <ImageOff size={22} strokeWidth={1.5} className="text-ink-faint" aria-hidden />
          <p className="font-medium">This message consists of images</p>
          <TextButton onClick={props.onShowRemote}>Show images</TextButton>
        </div>
      );
    }
    return (
      <Frame
        // The core sets the size of the text, so another size needs a new document.
        key={`${readingSize} ${images} ${dark}`}
        src={messageFrameUrl(message.id, { images, dark })}
        images={images}
      />
    );
  }
  return (
    <div
      tabIndex={0}
      aria-label="Message text"
      role="region"
      // A message can be light or dark on its own, so plain text brings its own colours.
      className={`min-h-0 flex-1 overflow-y-auto bg-sheet text-ink ${dark ? 'on-dark' : 'on-light'}`}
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

/** A page waits for its last image before it says that it is there. Nobody has to. */
const ENOUGH_MS = 700;

/** Isolated: its own origin, no scripts, no way to call VELORA. See docs/security. */
function Frame({ src, images }: { src: string; images: boolean }) {
  const [ready, setReady] = useState(false);
  useEffect(() => {
    if (!images) return;
    const timer = window.setTimeout(() => setReady(true), ENOUGH_MS);
    return () => window.clearTimeout(timer);
  }, [images]);
  return (
    <Handoff pending={!ready} skeleton={<TextSkeleton />}>
      <iframe
        title="Message text"
        src={src}
        sandbox="allow-popups allow-popups-to-escape-sandbox"
        referrerPolicy="no-referrer"
        onLoad={() => setReady(true)}
        // Until then it is white, also in the dark.
        className={`min-h-0 w-full flex-1 ${ready ? '' : 'opacity-0'}`}
      />
    </Handoff>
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

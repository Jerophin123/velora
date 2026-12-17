import { useQuery } from '@tanstack/react-query';
import { FilePen, Forward, Reply, ReplyAll } from 'lucide-react';
import { useLayoutEffect, useRef } from 'react';
import { TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { useCompose } from '@/features/compose/composeStore';
import { keyLabel, useKeys } from '@/features/shortcuts/shortcuts';
import { draftsQuery } from '@/lib/api/mail';
import { shortTime } from '@/lib/utilities/format';
import type { MessageDetail } from '@/types/generated/MessageDetail';
import { Conversation } from './Conversation';

/** Whether an answer to this message is being written below it, and whether it has all the room. */
export function useAnswering(id: string) {
  const answering = useCompose((state) => state.activeId !== null && state.below === id);
  const large = useCompose((state) => state.large);
  return { answering, covered: answering && large };
}

/** What follows a message: newer ones, drafts of an answer, and the place to write one. */
export function BelowMessage({ message }: { message: MessageDetail }) {
  const { answering, covered } = useAnswering(message.id);
  const place = useRef<HTMLElement>(null);
  const { setPlace, placeGone } = useCompose.getState();

  useLayoutEffect(() => {
    const element = place.current;
    if (!element) return;
    setPlace({ message: message.id, element });
    return () => placeGone(element, message.id);
  }, [message.id, setPlace, placeGone]);

  return (
    <>
      {!answering && (
        <div className="flex max-h-[40%] shrink-0 flex-col gap-2.5 overflow-y-auto border-t border-line px-7 py-3">
          {message.threadCount > 1 && <Conversation message={message} side="newer" />}
          <Drafts message={message} />
          <AnswerButtons message={message} />
        </div>
      )}
      {/* The compose panel puts its editor in here. */}
      <section
        ref={place}
        aria-label="Your answer"
        hidden={!answering}
        data-covered={covered || undefined}
        className="mx-3 mb-3 flex min-h-0 shrink-0 basis-[58%] flex-col rounded-panel border border-line-strong bg-raised data-covered:mt-3 data-covered:flex-1 [&[hidden]]:hidden"
      />
    </>
  );
}

function AnswerButtons({ message }: { message: MessageDetail }) {
  const start = useCompose((state) => state.start);
  const keys = useKeys();
  return (
    <div role="group" aria-label="Answer" className="flex flex-wrap gap-2">
      <Button title={keyLabel(keys.reply)} onClick={() => void start('reply', message.id)}>
        <Reply size={16} strokeWidth={1.75} aria-hidden />
        Reply
      </Button>
      <Button title={keyLabel(keys.replyAll)} onClick={() => void start('replyAll', message.id)}>
        <ReplyAll size={16} strokeWidth={1.75} aria-hidden />
        Reply to all
      </Button>
      <Button title={keyLabel(keys.forward)} onClick={() => void start('forward', message.id)}>
        <Forward size={16} strokeWidth={1.75} aria-hidden />
        Forward
      </Button>
    </div>
  );
}

/** Answers that were begun earlier and not sent. */
function Drafts({ message }: { message: MessageDetail }) {
  const { data: drafts = [] } = useQuery(draftsQuery);
  const openDraft = useCompose((state) => state.openDraft);
  const begun = drafts.filter(
    (draft) => draft.sourceId === message.id && draft.state === 'editing',
  );
  if (begun.length === 0) return null;
  return (
    <ul aria-label="Drafts of an answer" className="flex flex-col gap-1">
      {begun.map((draft) => (
        <li key={draft.id} className="flex items-center gap-2 text-small text-ink-soft">
          <FilePen size={15} strokeWidth={1.75} className="shrink-0 text-accent" aria-hidden />
          <span className="truncate">
            {draft.kind === 'forward' ? 'Forward' : 'Reply'} not sent yet, from{' '}
            {shortTime(new Date(draft.updatedAt), new Date())}
          </span>
          <TextButton onClick={() => openDraft(draft.id, message.id)}>Continue writing</TextButton>
        </li>
      ))}
    </ul>
  );
}

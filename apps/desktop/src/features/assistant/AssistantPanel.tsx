import { WandSparkles, X } from 'lucide-react';
import { useState } from 'react';
import { TextButton } from '@/components/ui/Banner';
import { IconButton } from '@/components/ui/IconButton';
import { MenuItem } from '@/components/ui/Menu';
import { MenuButton } from '@/components/ui/MenuButton';
import { ProgressButton } from '@/components/ui/ProgressButton';
import { useCompose } from '@/features/compose/composeStore';
import { toParagraphs } from '@/features/compose/text';
import { useToasts } from '@/stores/toasts';
import { Consent } from './Consent';
import { Origin } from './Origin';
import type { AssistantState } from './useAssistant';

interface AssistantProps {
  messageId: string;
  assistant: AssistantState;
  /** The form that asks what a reply should say. */
  replying: boolean;
  onReplying: (replying: boolean) => void;
}

export function AssistantMenu({ messageId, assistant, onReplying }: AssistantProps) {
  return (
    <MenuButton icon={WandSparkles} label="Assistant" disabled={assistant.answer.isPending}>
      {(close) => {
        const ask = (type: 'summarise' | 'actions') => () => {
          close();
          onReplying(false);
          assistant.ask({ type, messageId });
        };
        return (
          <>
            <MenuItem onSelect={ask('summarise')}>Summarise the conversation</MenuItem>
            <MenuItem onSelect={ask('actions')}>List what is asked of me</MenuItem>
            <MenuItem
              onSelect={() => {
                close();
                assistant.answer.reset();
                onReplying(true);
              }}
            >
              Draft a reply…
            </MenuItem>
            {assistant.status && (
              <p className="px-2.5 pt-2 pb-1">
                <Origin {...assistant.status} />
              </p>
            )}
          </>
        );
      }}
    </MenuButton>
  );
}

/** Shows an answer above the message. It is only text until the person does something with it. */
export function AssistantPanel(props: AssistantProps) {
  const { messageId, assistant, replying, onReplying } = props;
  const { answer } = assistant;
  const start = useCompose((state) => state.start);
  const [wish, setWish] = useState('');
  const open = replying || answer.status !== 'idle';
  return (
    <>
      <Consent assistant={assistant} />
      {open && (
        <section
          aria-label="Assistant"
          aria-busy={answer.isPending}
          className="max-h-[45%] shrink-0 overflow-y-auto border-b border-line bg-accent-soft px-7 py-4"
        >
          <header className="mb-1.5 flex items-center gap-2">
            <WandSparkles size={15} strokeWidth={1.75} className="text-accent" aria-hidden />
            <h2 className="font-semibold">Assistant</h2>
            <IconButton
              icon={X}
              label="Close the assistant"
              className="-mr-2 ml-auto"
              onClick={() => {
                answer.reset();
                onReplying(false);
              }}
            />
          </header>
          {replying && (
            <form
              className="mb-2 flex gap-2"
              onSubmit={(event) => {
                event.preventDefault();
                assistant.ask({ type: 'reply', messageId, wish });
              }}
            >
              <input
                type="text"
                autoFocus
                aria-label="What should the reply say?"
                placeholder="What should the reply say? For example: yes, but after Easter"
                value={wish}
                onChange={(event) => setWish(event.target.value)}
                className="h-8 min-w-0 flex-1 rounded-control border border-line-strong bg-sheet px-3 placeholder:text-ink-faint focus:border-accent focus:outline-none"
              />
              <ProgressButton type="submit" busy={answer.isPending}>
                Draft
              </ProgressButton>
            </form>
          )}
          {answer.isPending && !replying && <p role="status">Waiting for an answer…</p>}
          {answer.error && (
            <p role="alert" className="selectable text-danger">
              {answer.error.message}
            </p>
          )}
          {answer.data && (
            <>
              <p className="selectable text-read wrap-anywhere whitespace-pre-wrap">
                {answer.data.text}
              </p>
              <footer className="mt-3 flex flex-wrap items-center gap-x-4 gap-y-1">
                {replying && (
                  <TextButton
                    onClick={() => {
                      const { text } = answer.data;
                      void start('reply', messageId, ({ html }) => ({
                        html: toParagraphs(text) + html,
                      }));
                      answer.reset();
                      onReplying(false);
                    }}
                  >
                    Open as a draft
                  </TextButton>
                )}
                <TextButton
                  onClick={() =>
                    void navigator.clipboard
                      .writeText(answer.data.text)
                      .then(() => useToasts.getState().show('Copied.'))
                  }
                >
                  Copy
                </TextButton>
                <Origin {...answer.data} />
                <span className="text-small text-ink-faint">
                  Written by {answer.data.model}. It can be wrong.
                </span>
              </footer>
            </>
          )}
        </section>
      )}
    </>
  );
}

import { useQuery, useQueryClient } from '@tanstack/react-query';
import {
  Reply,
  Clock3,
  ArrowUpRight,
  Inbox,
  ListChecks,
  Bell,
  PenLine,
  Square,
  SquarePen,
  TriangleAlert,
  X,
} from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { Logo } from '@/components/layout/Logo';
import { useAutoReply, cancelAutoReply } from './autoReply';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import { SendIcon } from '@/components/ui/SendIcon';
import { Tooltip } from '@/components/ui/Tooltip';
import { IconButton } from '@/components/ui/IconButton';
import { Origin } from '@/features/assistant/Origin';
import { TurnedOff } from '@/features/assistant/TurnedOff';
import { ChatAnswer } from './ChatAnswer';
import { useSettings } from '@/features/settings/useSettings';
import { attempt } from '@/lib/api/attempt';
import { assistantQuery, refresh } from '@/lib/api/mail';

import { nameOf } from '@/lib/utilities/format';
import type { AssistantStatus } from '@/types/generated/AssistantStatus';
import { saveSettings } from './ability';
import { useChat, type Card, type Entry, type StepState } from './chatStore';
import { ask, decide, stop, directReply } from './conversation';

const IDEAS = [
  [ListChecks, 'What needs a reply?'],
  [Inbox, 'Summarise today’s mail'],
  [Bell, 'Remind me to reply tomorrow'],
  [PenLine, 'Help me draft a reply'],
] as const;

/** A conversation that works the application. What changes or sends mail waits for a click. */
export function ChatPanel() {
  const { entries, busy, activity, setOpen, clear } = useChat();
  const openSettings = useNavigation((state) => state.openSettings);
  const { assistant: mode } = useSettings();
  const { data: status } = useQuery(assistantQuery);
  const client = useQueryClient();
  const [typed, setTyped] = useState('');
  const [asking, setAsking] = useState<string | null>(null);
  const messageId = useNavigation((state) =>
    state.screen === 'mail' || state.screen === null ? state.messageId : null,
  );
  const permission = useAutoReply((state) => state.permission);
  const [target, setTarget] = useState<{ id: string; automatic: boolean } | null>(null);
  const submitLabel = target ? 'Review reply' : 'Send to the assistant';
  const input = useRef<HTMLTextAreaElement>(null);
  const end = useRef<HTMLDivElement>(null);
  const deciding = entries.some((entry) => entry.kind === 'card' && entry.state === 'open');

  const executing = entries.some((entry) => entry.kind === 'card' && entry.state === 'working');
  const runningStep = entries.some((entry) => entry.kind === 'step' && entry.state === 'working');
  const active = busy && (runningStep || !deciding || executing);

  const latest = entries.at(-1);
  useEffect(() => {
    end.current?.scrollIntoView({ block: 'end' });
  }, [latest, busy]);

  const submit = (question: string) => {
    if (!question.trim() || (busy && !deciding)) return;
    if (target) {
      if (busy) return;
      void directReply(client, target.id, question.trim(), target.automatic);
      setTarget(null);
      setTyped('');
      return;
    }
    const exact = /^reply(?: to this (?:email|message))? with:\s*([\s\S]+)$/i.exec(question.trim());
    if (!busy && messageId && exact?.[1]) {
      void directReply(client, messageId, exact[1], false);
      setTyped('');
      return;
    }
    if (!status || status.problem) return;
    if (status?.needsChatConsent) {
      setAsking(question);
      return;
    }
    setTyped('');
    void ask(client, question.trim());
  };
  const agree = async () => {
    const question = asking;
    setAsking(null);
    if (!status || !question) return;
    const saved = await attempt(
      saveSettings(client, { assistantChatConsent: status.origin }).then(() => true),
    );
    if (!saved) return;
    await refresh(client, 'assistant');
    setTyped('');
    await ask(client, question.trim());
  };

  return (
    <aside
      aria-label="Ask VELORA"
      className="chat-panel relative flex w-[380px] shrink-0 flex-col overflow-hidden rounded-panel bg-sheet shadow-panel max-[1359px]:fixed max-[1359px]:top-[calc(var(--window-bar-height,0px)+10px)] max-[1359px]:bottom-2.5 max-[1359px]:right-2.5 max-[1359px]:z-30 max-[1359px]:max-w-[calc(100vw-20px)] max-[1359px]:shadow-float"
    >
      <header className="flex items-center gap-1 border-b border-line py-2.5 pr-2.5 pl-5">
        <Logo size={19} />
        <h2 className="mr-auto ml-1.5 font-semibold">Ask VELORA</h2>
        {entries.length > 0 && (
          <IconButton
            icon={SquarePen}
            label="Start a new conversation"
            onClick={() => {
              stop();
              clear();
              setTarget(null);
              setTyped('');
            }}
          />
        )}
        <IconButton icon={X} label="Close" onClick={() => setOpen(false)} />
      </header>

      {permission && (
        <div className="flex items-center gap-2 border-b border-line bg-accent-soft px-4 py-2 text-small">
          <Clock3 size={15} aria-hidden className="shrink-0" />
          <span className="min-w-0 flex-1 wrap-anywhere">
            One auto-reply to {permission.sender} until{' '}
            {new Date(permission.until).toLocaleString()}
          </span>
          <button type="button" className="font-semibold text-accent" onClick={cancelAutoReply}>
            Cancel
          </button>
        </div>
      )}
      {mode === 'off' ? (
        <div className="p-5">
          <TurnedOff onLeave={() => setOpen(false)}>
            Here you can ask about your mail and have VELORA work for you: find and read messages,
            write and send emails, sort, snooze, set reminders and change settings. This needs the
            assistant, which is off.
          </TurnedOff>
        </div>
      ) : (
        <>
          <div
            role="log"
            aria-label="Conversation"
            aria-busy={active}
            className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-5 py-4"
          >
            {entries.length === 0 && (
              <div className="my-auto">
                <h3 className="mb-1 text-title font-semibold">How can I help?</h3>
                <p className="mb-5 text-pretty text-ink-soft">
                  Ask about your mail, write a reply or set a reminder. You choose what gets sent.
                </p>
                <ul className="divide-y divide-line border-y border-line">
                  {IDEAS.map(([Icon, idea]) => (
                    <li key={idea}>
                      <button
                        type="button"
                        onClick={() => {
                          setTarget(null);
                          setTyped(idea);
                          input.current?.focus();
                        }}
                        className="group flex w-full items-center gap-3 px-1 py-3 text-left transition-colors hover:bg-hover"
                      >
                        <Icon size={16} className="text-accent" aria-hidden />
                        {idea}
                        <ArrowUpRight
                          size={14}
                          className="ml-auto text-ink-faint group-hover:text-accent"
                          aria-hidden
                        />
                      </button>
                    </li>
                  ))}
                </ul>
              </div>
            )}
            {entries.map((entry) => (
              <EntryView key={entry.id} entry={entry} />
            ))}
            <div ref={end} />
          </div>

          <form
            className="p-3 pt-1"
            onSubmit={(event) => {
              event.preventDefault();
              submit(typed);
            }}
          >
            <div
              role="status"
              className="flex items-center gap-2 px-1 text-small font-medium text-accent empty:hidden mb-2"
            >
              {busy && !runningStep && (
                <>
                  {active ? <StepIcon state="working" /> : <Clock3 size={14} aria-hidden />}
                  {executing
                    ? 'Applying changes…'
                    : deciding
                      ? 'Waiting for your review'
                      : activity}
                </>
              )}
            </div>
            <div data-active={active || undefined} className="agent-input rounded-panel p-0.5">
              <div className="flex flex-col rounded-[calc(var(--radius-panel)-2px)] bg-raised p-2">
                {target && (
                  <div className="mb-1 flex items-center justify-between pl-1 text-small font-medium text-accent">
                    {target.automatic
                      ? 'Next direct email · once within 24 hours'
                      : 'Reply to the selected email'}
                    <IconButton
                      icon={X}
                      label="Cancel reply mode"
                      onClick={() => {
                        setTarget(null);
                        setTyped('');
                      }}
                    />
                  </div>
                )}
                <textarea
                  ref={input}
                  autoFocus
                  aria-label="Your message"
                  rows={2}
                  placeholder={target ? 'Write the exact reply…' : 'Ask VELORA…'}
                  value={typed}
                  onChange={(event) => setTyped(event.target.value)}
                  onKeyDown={(event) => {
                    if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing) {
                      return;
                    }
                    event.preventDefault();
                    submit(typed);
                  }}
                  className="max-h-40 min-h-14 w-full resize-none overflow-y-auto bg-transparent px-1.5 py-1 text-base leading-5 wrap-anywhere [field-sizing:content] placeholder:text-ink-faint focus:outline-none"
                />
                <div className="flex items-center gap-1">
                  {!busy && !target && messageId ? (
                    <>
                      <button
                        type="button"
                        className="flex items-center gap-1.5 rounded-control px-2 py-1.5 text-small text-ink-soft hover:bg-hover"
                        onClick={() => {
                          setTarget({ id: messageId, automatic: false });
                          input.current?.focus();
                        }}
                      >
                        <Reply size={14} aria-hidden />
                        Reply
                      </button>
                      {!permission && (
                        <button
                          type="button"
                          className="flex items-center gap-1.5 rounded-control px-2 py-1.5 text-small text-ink-soft hover:bg-hover"
                          onClick={() => {
                            setTarget({ id: messageId, automatic: true });
                            input.current?.focus();
                          }}
                        >
                          <Clock3 size={14} aria-hidden />
                          Auto-reply once
                        </button>
                      )}
                    </>
                  ) : (
                    <span className="px-1.5 text-small text-ink-faint">
                      {target ? 'Review before sending' : 'Shift + Enter for a new line'}
                    </span>
                  )}
                  <div className="ml-auto" />
                  {busy && !deciding ? (
                    <IconButton icon={Square} label="Stop" onClick={stop} />
                  ) : (
                    <Tooltip label={submitLabel} shortcut="Enter">
                      <button
                        type="submit"
                        aria-label={submitLabel}
                        disabled={!typed.trim() || (!target && (!status || !!status.problem))}
                        className="grid size-9 place-items-center rounded-control bg-accent text-accent-ink transition duration-150 enabled:hover:brightness-110 enabled:active:scale-95 disabled:bg-hover disabled:text-ink-faint"
                      >
                        <SendIcon size={21} />
                      </button>
                    </Tooltip>
                  )}
                </div>
              </div>
            </div>
            <p className="mt-2 px-1">
              {target ? (
                <span className="text-small text-ink-faint">Local · No model used</span>
              ) : status?.problem ? (
                <span role="alert" className="text-small text-danger">
                  {status.problem}{' '}
                  <button
                    type="button"
                    className="font-medium text-accent underline underline-offset-2"
                    onClick={() => {
                      setOpen(false);
                      openSettings('assistant');
                    }}
                  >
                    Assistant settings
                  </button>
                </span>
              ) : (
                status && <Origin {...status} />
              )}
            </p>
          </form>
        </>
      )}
      {asking !== null && status && (
        <ChatConsent
          status={status}
          onAgree={() => void agree()}
          onRefuse={() => setAsking(null)}
        />
      )}
    </aside>
  );
}

function ChatConsent({
  status,
  onAgree,
  onRefuse,
}: {
  status: AssistantStatus;
  onAgree: () => void;
  onRefuse: () => void;
}) {
  return (
    <Dialog title="May the chat look through your mail?" onClose={onRefuse}>
      <div className="flex flex-col gap-3 text-pretty text-ink-soft">
        <p>
          To answer you, the assistant can search your stored mail and read conversations. Whatever
          it finds, with names, addresses and text, is sent to{' '}
          <strong className="selectable text-ink wrap-anywhere">{status.origin}</strong> together
          with what you write, the names of your accounts and the message on your screen. What
          happens to it there is up to that service.
        </p>
        <p>
          Passwords, attachments and encrypted messages are never sent. Nothing is sent before you
          ask something. You can withdraw this in Settings, Assistant.
        </p>
      </div>
      <div className="mt-5 flex justify-end gap-2">
        <Button variant="ghost" autoFocus onClick={onRefuse}>
          Do not allow
        </Button>
        <Button variant="primary" onClick={onAgree}>
          Allow and ask
        </Button>
      </div>
    </Dialog>
  );
}

function EntryView({ entry }: { entry: Entry }) {
  switch (entry.kind) {
    case 'person':
      return (
        <p className="selectable max-w-[88%] self-end rounded-control bg-selected px-3 py-2 wrap-anywhere whitespace-pre-wrap">
          {entry.text}
        </p>
      );
    case 'assistant':
      return <ChatAnswer text={entry.text} />;
    case 'step':
    case 'did': {
      const state = entry.kind === 'step' ? entry.state : 'done';
      return (
        <div className="chat-step text-small text-ink-soft" data-state={state}>
          <StepIcon state={state} />
          <span className="min-w-0 wrap-anywhere">{entry.text}</span>
        </div>
      );
    }
    case 'problem':
      return (
        <p role="alert" className="selectable border-l-4 border-danger pl-3 text-pretty">
          {entry.text}
        </p>
      );
    case 'card':
      return <CardView id={entry.id} card={entry} />;
  }
}

function StepIcon({ state }: { state: StepState }) {
  return (
    <svg
      role="img"
      aria-label={
        { working: 'In progress', done: 'Completed', stopped: 'Stopped', failed: 'Failed' }[state]
      }
      width="17"
      height="17"
      viewBox="0 0 20 20"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.7"
      strokeLinecap="round"
      strokeLinejoin="round"
      className={state === 'failed' ? 'shrink-0 text-danger' : 'shrink-0 text-accent'}
    >
      <circle cx="10" cy="10" r="8" opacity=".18" fill="currentColor" fillOpacity=".35" />
      {state === 'working' ? (
        <path className="step-orbit" d="M10 2a8 8 0 0 1 8 8" />
      ) : state === 'done' ? (
        <path className="step-tick" pathLength="1" d="m6 10 2.7 2.8L14 7.3" />
      ) : state === 'failed' ? (
        <path d="m7 7 6 6m0-6-6 6" />
      ) : (
        <path d="M7 10h6" />
      )}
    </svg>
  );
}

const MOST_SHOWN = 5;

/** What the assistant wants to change, with everything that matters about it. */
function CardView({ id, card }: { id: number; card: Card }) {
  const { proposal, state, result } = card;
  const { title, button, facts = [], messages = [], text, warning, edit } = proposal;
  const [all, setAll] = useState(false);
  const shown = all ? messages : messages.slice(0, MOST_SHOWN);
  return (
    <section aria-label={title} className="rounded-control border border-line-strong p-3.5">
      <h3 className="mb-2 font-semibold">{title}</h3>
      {facts.length > 0 && (
        <dl className="selectable mb-2 grid grid-cols-[auto_minmax(0,1fr)] gap-x-3 gap-y-0.5">
          {facts.map(([name, value]) => (
            <div key={name} className="contents">
              <dt className="text-ink-faint">{name}</dt>
              <dd className="wrap-anywhere">{value}</dd>
            </div>
          ))}
        </dl>
      )}
      {messages.length > 0 && (
        <ul className="mb-2 flex flex-col gap-1">
          {shown.map((message) => (
            <li key={message.id} className="min-w-0">
              <span className="block truncate font-medium">{message.subject || 'No subject'}</span>
              <span className="block truncate text-small text-ink-faint">
                {nameOf(message.from)}
              </span>
            </li>
          ))}
          {messages.length > MOST_SHOWN && (
            <li>
              <button
                type="button"
                aria-expanded={all}
                onClick={() => setAll(!all)}
                className="text-small font-medium text-accent hover:underline"
              >
                {all ? 'Show fewer' : `Show all ${messages.length}`}
              </button>
            </li>
          )}
        </ul>
      )}
      {text !== undefined && (
        <p className="selectable mb-2 max-h-72 overflow-y-auto rounded-control bg-hover p-3 wrap-anywhere whitespace-pre-wrap">
          {text}
        </p>
      )}
      {warning && state === 'open' && (
        <p role="note" className="mb-2 flex gap-2 text-small text-danger">
          <TriangleAlert size={15} className="mt-px shrink-0" aria-hidden />
          {warning}
        </p>
      )}
      {state === 'open' || state === 'working' ? (
        <div className="mt-3 flex flex-wrap gap-2">
          <Button
            variant="primary"
            disabled={state === 'working'}
            onClick={() => decide(id, 'yes')}
          >
            {state === 'working' ? <StepIcon state="working" /> : button === 'Send' && <SendIcon />}
            {button}
          </Button>
          {edit && (
            <Button disabled={state === 'working'} onClick={() => decide(id, 'edit')}>
              Edit first
            </Button>
          )}
          <Button variant="ghost" disabled={state === 'working'} onClick={() => decide(id, 'no')}>
            Do not
          </Button>
        </div>
      ) : (
        <p
          role={state === 'failed' ? 'alert' : 'status'}
          className={`flex items-start gap-2 text-small ${state === 'failed' ? 'text-danger' : 'text-ink-faint'}`}
        >
          {(state !== 'done' || card.showTick) && (
            <StepIcon state={state === 'refused' ? 'stopped' : state} />
          )}
          <span>{result}</span>
        </p>
      )}
    </section>
  );
}

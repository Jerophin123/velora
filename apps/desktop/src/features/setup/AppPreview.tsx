import { useState, type CSSProperties } from 'react';
import { PLACES } from '@/app/router/places';
import { Logo } from '@/components/layout/Logo';
import { MessageRow } from '@/features/inbox/MessageRows';
import { useLayout } from '@/features/settings/useLayout';
import { useSettings } from '@/features/settings/useSettings';
import type { MessageSummary } from '@/types/generated/MessageSummary';

const NOTHING = () => undefined;

const example = (
  id: number,
  name: string,
  subject: string,
  preview: string,
  hoursAgo: number,
  change: Partial<MessageSummary> = {},
): MessageSummary => ({
  id: `example-${id}`,
  accountId: 'example',
  threadId: `example-${id}`,
  threadCount: 1,
  from: { name, email: '' },
  to: [],
  subject,
  preview,
  receivedAt: Date.now() - hoursAgo * 3_600_000,
  read: true,
  starred: false,
  answered: false,
  forwarded: false,
  hasAttachments: false,
  snoozedUntil: null,
  followUpAt: null,
  category: 'people',
  priority: false,
  labels: [],
  mailboxIds: [],
  ...change,
});

const TEXT =
  'The second draft is ready. I moved the chapter about the harbour to the front, because it reads better as a beginning. Could you look at the opening pages before Thursday?';

interface AppPreviewProps {
  className?: string;
  height?: number;
  /** Its rows come in one after another, like new mail. */
  arriving?: boolean;
}

/**
 * The look of the application, drawn with its real message rows and the settings chosen so far.
 * The messages are examples, and the caption says so.
 */
export function AppPreview({ className = '', height = 400, arriving = false }: AppPreviewProps) {
  const { density } = useSettings();
  const [layout] = useLayout();
  const [now] = useState(() => new Date());
  const [messages] = useState(() => [
    example(1, 'Mira Holm', 'Second draft', TEXT, 0.4, { read: false, priority: true }),
    example(2, 'Jonas Beck', 'Re: Saturday walk', 'Ten at the old bridge, bring a coat.', 2, {
      threadCount: 4,
    }),
    example(3, 'City Library', 'Your loan ends on Friday', 'Two books are due this week.', 5),
    example(4, 'Ines Duarte', 'Photos from the workshop', 'All of them are attached.', 27, {
      hasAttachments: true,
      starred: true,
    }),
    example(5, 'Tomas Lind', 'Invoice for October', 'Thank you, it was a pleasure.', 30, {
      hasAttachments: true,
    }),
  ]);
  const shown = layout === 'bottom' ? messages.slice(0, 3) : messages;

  return (
    <figure className={className}>
      <div
        inert
        aria-hidden
        style={{ height }}
        className="flex gap-2 overflow-hidden rounded-panel bg-desk p-2 text-ink shadow-float"
      >
        <div className="flex w-[150px] shrink-0 flex-col gap-0.5 px-1 pt-2">
          <span className="mb-3 flex items-center gap-2 px-1.5">
            <Logo size={17} />
            <span className="text-small font-semibold tracking-[0.14em]">VELORA</span>
          </span>
          {PLACES.filter(({ group }) => group === 'main' || group === 'mail').map((place) => (
            <span
              key={place.id}
              className={`flex h-7 items-center gap-2 rounded-full px-1.5 text-small ${place.id === 'inbox' ? 'bg-selected font-medium' : 'text-ink-soft'}`}
            >
              <place.icon size={14} strokeWidth={1.75} className="shrink-0" />
              <span className="truncate">{place.title}</span>
            </span>
          ))}
        </div>
        <div
          className={`flex min-w-0 flex-1 overflow-hidden rounded-[10px] bg-sheet shadow-panel ${layout === 'bottom' ? 'flex-col' : ''}`}
        >
          <div className={`p-2 ${layout === 'right' ? 'w-[52%] border-r border-line' : 'w-full'}`}>
            <p className="px-2 pt-1 pb-2 text-read font-semibold">All inboxes</p>
            {shown.map((message, index) => (
              <div
                key={message.id}
                className={arriving ? 'preview-row' : undefined}
                style={
                  {
                    height: density === 'compact' ? 52 : 80,
                    '--i': index,
                  } as CSSProperties
                }
              >
                <MessageRow
                  id={message.id}
                  message={message}
                  now={now}
                  position={index + 1}
                  compact={density === 'compact'}
                  open={index === 0}
                  picked={false}
                  picking={false}
                  outgoing={false}
                  labels={[]}
                  accounts={[]}
                  onOpen={NOTHING}
                  onPick={NOTHING}
                  onMenu={NOTHING}
                />
              </div>
            ))}
          </div>
          {layout !== 'off' && (
            <div
              className={`min-w-0 flex-1 p-4 ${layout === 'bottom' ? 'border-t border-line' : ''}`}
            >
              <p className="text-read font-semibold">Second draft</p>
              <p className="mb-3 text-small text-ink-faint">Mira Holm</p>
              <p className="text-pretty text-ink-soft">{TEXT}</p>
            </div>
          )}
        </div>
      </div>
      <figcaption className="mt-3 text-small text-ink-faint">
        Illustration with example messages
      </figcaption>
    </figure>
  );
}

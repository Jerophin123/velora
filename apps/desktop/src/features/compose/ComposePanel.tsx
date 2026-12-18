import { useQuery } from '@tanstack/react-query';
import { X } from 'lucide-react';
import { lazy, Suspense, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { ErrorState } from '@/components/feedback/ErrorState';
import { IconButton } from '@/components/ui/IconButton';
import { usePresence } from '@/hooks/usePresence';
import { draftsQuery } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { useChat } from '@/features/chat/chatStore';
import { useCompose } from './composeStore';

// The text editor is a third of the interface, so it must not slow down the start.
const DraftEditor = lazy(() =>
  import('./DraftEditor').then((module) => ({ default: module.DraftEditor })),
);

/** The draft on screen, above the ones that were put aside. */
export function ComposePanel() {
  const { activeId, openIds, below, large } = useCompose();
  const aside = openIds.filter((id) => id !== activeId);
  const chat = useChat((state) => state.open);
  // A panel that leaves keeps its place, so an answer below a message does not become a window.
  const { shown, leaving } = usePresence(
    activeId === null ? null : { id: activeId, below, large },
    180,
    (a, b) => a.id === b.id && a.below === b.below && a.large === b.large,
  );
  return (
    <div
      // Beside the chat where there is room for both, and above it otherwise.
      data-chat={chat || undefined}
      className="pointer-events-none fixed right-5 bottom-5 z-40 flex max-h-[calc(100vh-40px-var(--window-bar-height,0px))] flex-col items-end gap-2 min-[1100px]:data-chat:right-[410px]"
    >
      <div className="grid min-h-0 grid-rows-[minmax(0,1fr)] justify-items-end">
        {shown && (
          <Panel
            key={shown.id}
            id={shown.id}
            below={shown.below}
            large={shown.large}
            leaving={leaving}
          />
        )}
      </div>
      {aside.length > 0 && <Aside ids={aside} />}
    </div>
  );
}

function Aside({ ids }: { ids: string[] }) {
  const { openDraft, forget } = useCompose();
  const { data: drafts = [] } = useQuery(draftsQuery);
  return (
    <ul
      aria-label="Open drafts"
      className="pointer-events-auto flex max-w-[calc(100vw-40px)] flex-wrap justify-end gap-2"
    >
      {ids.map((id) => {
        const title = drafts.find((draft) => draft.id === id)?.content.subject || 'New message';
        return (
          <li
            key={id}
            className="flex h-9 max-w-[240px] items-center rounded-control bg-raised pl-3.5 shadow-float"
          >
            <button
              type="button"
              aria-label={`Continue “${title}”`}
              onClick={() => openDraft(id)}
              className="truncate font-medium"
            >
              {title}
            </button>
            <IconButton icon={X} label={`Put away “${title}”`} onClick={() => forget(id)} />
          </li>
        );
      })}
    </ul>
  );
}

interface PanelProps {
  id: string;
  below: string | null;
  large: boolean;
  /** Animates away, see `usePresence`. */
  leaving: boolean;
}

/**
 * The editor lives in an element of its own that is moved between the open message and a window.
 * So nothing that is being written is lost or loaded again when it moves.
 */
function Panel({ id, below, large, leaving }: PanelProps) {
  const forget = useCompose((state) => state.forget);
  const place = useCompose((state) => state.place);
  const frame = useRef<HTMLElement>(null);
  const [host] = useState(() => {
    const element = document.createElement('div');
    element.className = 'flex min-h-0 flex-1 flex-col';
    return element;
  });
  const inline = below !== null;
  const target = inline && place?.message === below ? place.element : null;
  useLayoutEffect(() => {
    const parent = inline ? target : frame.current;
    if (!parent || host.parentElement === parent) return;
    parent.append(host);
    // Moving an element takes the cursor out of it.
    host.querySelector<HTMLElement>('[contenteditable=true], textarea')?.focus();
  }, [host, inline, target]);
  useLayoutEffect(() => () => host.remove(), [host]);

  const { data, error } = useQuery({
    queryKey: ['draft', id],
    queryFn: () => call('draft_get', { id }),
    // Always starts from what is stored, never from an earlier visit.
    staleTime: 0,
    gcTime: 0,
  });
  return (
    <>
      {!inline && (
        <section
          ref={frame}
          role="dialog"
          aria-label="New message"
          data-leaving={leaving || undefined}
          data-large={large || undefined}
          className="compose-in pointer-events-auto col-start-1 row-start-1 flex h-[620px] max-h-full min-h-0 w-[min(620px,calc(100vw-40px))] shrink flex-col rounded-panel bg-raised shadow-float data-large:h-[calc(100vh-40px-var(--window-bar-height,0px))] data-large:w-[min(960px,calc(100vw-40px))]"
        />
      )}
      {createPortal(
        data ? (
          <Suspense>
            <DraftEditor draft={data} large={large} inline={inline} />
          </Suspense>
        ) : (
          error && (
            <>
              <header className="flex justify-end p-2">
                <IconButton icon={X} label="Close" onClick={() => forget(id)} />
              </header>
              <div className="m-auto p-6">
                <ErrorState title="This draft could not be opened" message={error.message} />
              </div>
            </>
          )
        ),
        host,
      )}
    </>
  );
}

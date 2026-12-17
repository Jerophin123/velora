import { useQuery } from '@tanstack/react-query';
import { X } from 'lucide-react';
import { AnimatePresence, motion } from 'motion/react';
import { lazy, Suspense, useState } from 'react';
import { ErrorState } from '@/components/feedback/ErrorState';
import { IconButton } from '@/components/ui/IconButton';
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
  const { activeId, openIds } = useCompose();
  const aside = openIds.filter((id) => id !== activeId);
  const chat = useChat((state) => state.open);
  return (
    <div
      // Beside the chat where there is room for both, and above it otherwise.
      data-chat={chat || undefined}
      className="pointer-events-none fixed right-5 bottom-5 z-40 flex max-h-[calc(100vh-40px-var(--window-bar-height,0px))] flex-col items-end gap-2 min-[1100px]:data-chat:right-[410px]"
    >
      {/* One cell for both, so that a panel that leaves does not push the next one away. The
          "popLayout" of Motion would add a style element, which the security policy forbids. */}
      <div className="grid min-h-0 grid-rows-[minmax(0,1fr)] justify-items-end">
        <AnimatePresence>{activeId && <Panel key={activeId} id={activeId} />}</AnimatePresence>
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

function Panel({ id }: { id: string }) {
  const [large, setLarge] = useState(false);
  const forget = useCompose((state) => state.forget);
  const { data, error } = useQuery({
    queryKey: ['draft', id],
    queryFn: () => call('draft_get', { id }),
    // Always starts from what is stored, never from an earlier visit.
    staleTime: 0,
    gcTime: 0,
  });
  return (
    <motion.section
      role="dialog"
      aria-label="New message"
      initial={{ opacity: 0, y: 16 }}
      animate={{ opacity: 1, y: 0 }}
      exit={{ opacity: 0, y: 8 }}
      transition={{ duration: 0.18, ease: 'easeOut' }}
      data-large={large || undefined}
      className="pointer-events-auto col-start-1 row-start-1 flex h-[620px] max-h-full min-h-0 w-[min(620px,calc(100vw-40px))] shrink flex-col rounded-panel bg-raised shadow-float data-large:h-[calc(100vh-40px-var(--window-bar-height,0px))] data-large:w-[min(960px,calc(100vw-40px))]"
    >
      {data ? (
        <Suspense>
          <DraftEditor draft={data} large={large} onLarge={setLarge} />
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
      )}
    </motion.section>
  );
}

import { create } from 'zustand';
import { useNavigation } from '@/app/router/navigation';
import { attempt } from '@/lib/api/attempt';
import { call } from '@/lib/tauri/bridge';
import { fullTime } from '@/lib/utilities/format';
import { useToasts } from '@/stores/toasts';
import type { ComposeKind } from '@/types/generated/ComposeKind';
import type { DraftContent } from '@/types/generated/DraftContent';

type Fill = (content: DraftContent) => Partial<DraftContent>;

/** A stored draft that is not shown yet. `fill` changes what it says. */
export async function createDraft(kind: ComposeKind, source: string | null, fill?: Fill) {
  // The quote names the date as this person reads it, which Rust does not know.
  const answered = source ? await call('message_open', { id: source }) : null;
  const when = answered ? fullTime(new Date(answered.detail.receivedAt)) : '';
  const { view } = useNavigation.getState();
  let account = null;
  if (view.kind === 'mailbox') {
    const mailboxes = await call('mailboxes_list');
    account = mailboxes.find((mailbox) => mailbox.id === view.mailboxId)?.accountId ?? null;
  }
  const draft = await call('draft_create', { kind, source, account, when });
  if (!fill) return draft;
  const content = { ...draft.content, ...fill(draft.content) };
  return call('draft_save', { id: draft.id, content });
}

interface ComposeState {
  /** Drafts at hand, in the order they were opened. At most one of them is on screen. */
  openIds: string[];
  /** The draft in the compose panel. Null while all of them are put aside. */
  activeId: string | null;
  /** Drafts that were just created, so closing them untouched removes them again. */
  fresh: string[];
  /** Counts files dropped on the window, which wait to be attached. */
  drops: number;
  /** Saves or removes the draft on screen. Set by the editor while it is there. */
  leave: (() => Promise<boolean>) | null;
  /** Starts a draft. `fill` changes what it says before it is shown. */
  start: (kind: ComposeKind, source?: string, fill?: Fill) => Promise<void>;
  openDraft: (id: string) => void;
  /** Saves and closes the draft on screen. */
  close: () => Promise<void>;
  /** Saves the draft on screen and keeps it at hand. */
  putAside: () => Promise<void>;
  /** Drops a draft that was sent or deleted. */
  forget: (id: string) => void;
  filesDropped: () => void;
}

export const useCompose = create<ComposeState>((set, get) => {
  /** Nothing that was written is ever lost by opening something else. */
  const leave = async () => {
    const saved = (await get().leave?.()) ?? true;
    if (saved) set({ activeId: null, leave: null });
    else useToasts.getState().show('This message could not be saved yet.', { tone: 'danger' });
    return saved;
  };
  const show = (id: string) =>
    set(({ openIds }) => ({
      openIds: openIds.includes(id) ? openIds : [...openIds, id],
      activeId: id,
      leave: null,
    }));
  return {
    openIds: [],
    activeId: null,
    fresh: [],
    drops: 0,
    leave: null,
    start: async (kind, source, fill) => {
      if (!(await leave())) return;
      const draft = await attempt(createDraft(kind, source ?? null, fill));
      if (!draft) return;
      set({ fresh: [...get().fresh, draft.id] });
      show(draft.id);
    },
    openDraft: (id) => {
      if (get().activeId === id) return;
      void leave().then((ok) => ok && show(id));
    },
    close: async () => {
      const id = get().activeId;
      if (id && (await leave())) get().forget(id);
    },
    putAside: async () => void (await leave()),
    forget: (id) =>
      set(({ openIds, activeId, fresh, leave }) => ({
        openIds: openIds.filter((other) => other !== id),
        fresh: fresh.filter((other) => other !== id),
        ...(activeId === id ? { activeId: null, leave: null } : { activeId, leave }),
      })),
    filesDropped: () => set({ drops: get().drops + 1 }),
  };
});

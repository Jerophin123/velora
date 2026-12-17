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

/** Where the open message leaves room to write an answer. */
interface Place {
  message: string;
  element: HTMLElement;
}

interface ComposeState {
  /** Drafts at hand, in the order they were opened. At most one of them is on screen. */
  openIds: string[];
  /** The draft on screen. Null while all of them are put aside. */
  activeId: string | null;
  /** The message that the draft on screen is written below. Null if it has a window of its own. */
  below: string | null;
  place: Place | null;
  /** The draft on screen has all the room there is. */
  large: boolean;
  /** Drafts that were just created, so closing them untouched removes them again. */
  fresh: string[];
  /** Counts files dropped on the window, which wait to be attached. */
  drops: number;
  /** Saves or removes the draft on screen. Set by the editor while it is there. */
  leave: (() => Promise<boolean>) | null;
  /**
   * Starts a draft. `fill` changes what it says before it is shown. An answer to the open message
   * is written below it, everything else in a window.
   */
  start: (kind: ComposeKind, source?: string, fill?: Fill) => Promise<void>;
  /** With a message that is open, the draft is shown below it. */
  openDraft: (id: string, below?: string | null) => void;
  /** Takes an answer out of the message into a window. */
  popOut: () => void;
  setLarge: (large: boolean) => void;
  /** Saves and closes the draft on screen. */
  close: () => Promise<void>;
  /** Saves the draft on screen and keeps it at hand. */
  putAside: () => Promise<void>;
  /** Drops a draft that was sent or deleted. */
  forget: (id: string) => void;
  filesDropped: () => void;
  setPlace: (place: Place) => void;
  placeGone: (element: HTMLElement, message: string) => void;
}

const NOWHERE = { activeId: null, leave: null, below: null, large: false } as const;

/** The message that is on screen or about to be. */
function openMessageId() {
  const { screen, messageId } = useNavigation.getState();
  return screen === null || screen === 'mail' ? messageId : null;
}

export const useCompose = create<ComposeState>((set, get) => {
  let leaving: Promise<boolean> | null = null;
  /** Nothing that was written is ever lost by opening something else. */
  const leave = () => {
    leaving ??= save().finally(() => (leaving = null));
    return leaving;
  };
  const save = async () => {
    const { activeId, below } = get();
    const saved = (await get().leave?.()) ?? true;
    if (!saved) {
      useToasts.getState().show('This message could not be saved yet.', { tone: 'danger' });
      return false;
    }
    // An answer is found again below its message, so it does not wait in a corner.
    if (activeId && below) get().forget(activeId);
    set(NOWHERE);
    return true;
  };
  const show = (id: string, below: string | null) =>
    set(({ openIds }) => ({
      ...NOWHERE,
      openIds: openIds.includes(id) ? openIds : [...openIds, id],
      activeId: id,
      below,
    }));
  return {
    ...NOWHERE,
    openIds: [],
    place: null,
    fresh: [],
    drops: 0,
    start: async (kind, source, fill) => {
      if (!(await leave())) return;
      const draft = await attempt(createDraft(kind, source ?? null, fill));
      if (!draft) return;
      set({ fresh: [...get().fresh, draft.id] });
      show(draft.id, source !== undefined && source === openMessageId() ? source : null);
    },
    openDraft: (id, below = null) => {
      if (get().activeId === id) return;
      void leave().then((ok) => ok && show(id, below === openMessageId() ? below : null));
    },
    popOut: () => set({ below: null, large: false }),
    setLarge: (large) => set({ large }),
    close: async () => {
      const id = get().activeId;
      if (id && (await leave())) get().forget(id);
    },
    putAside: async () => void (await leave()),
    forget: (id) =>
      set(({ openIds, activeId, fresh }) => ({
        openIds: openIds.filter((other) => other !== id),
        fresh: fresh.filter((other) => other !== id),
        ...(activeId === id && NOWHERE),
      })),
    filesDropped: () => set({ drops: get().drops + 1 }),
    setPlace: (place) => set({ place }),
    placeGone: (element, message) => {
      if (get().place?.element === element) set({ place: null });
      // A change of the layout gives the same message a new place at once.
      queueMicrotask(() => {
        if (get().below !== message || get().place?.message === message) return;
        // If it cannot be saved it gets a window, so that it stays in sight.
        void leave().then((saved) => !saved && get().below === message && get().popOut());
      });
    },
  };
});

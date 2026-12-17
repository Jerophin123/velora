import { create } from 'zustand';
import type { ChatTurn } from '@/types/generated/ChatTurn';
import type { MessageSummary } from '@/types/generated/MessageSummary';

/** What came of something the assistant did or asked for. */
export interface Outcome {
  /** Shown to the person. */
  note: string;
  /** Told to the assistant. The same as the note when left out. */
  data?: string;
}

/** Something that only happens when the person presses the button. */
export interface Proposal {
  title: string;
  /** What the button says. */
  button: string;
  /** Names and values, such as who a message goes to. */
  facts?: [string, string][];
  messages?: MessageSummary[];
  /** The exact text that would be sent. */
  text?: string;
  warning?: string;
  carryOut: () => Promise<Outcome>;
  /** Cleans up what was prepared. */
  refuse?: () => Promise<unknown>;
  /** Lets the person go on by themselves. */
  edit?: () => void;
}

export type CardState = 'open' | 'working' | 'done' | 'refused' | 'failed';
export interface Card {
  kind: 'card';
  proposal: Proposal;
  state: CardState;
  /** What came of it, once it is decided. */
  result: string;
  showTick?: boolean;
}
export type StepState = 'working' | 'done' | 'failed' | 'stopped';
interface Progress {
  kind: 'step';
  state: StepState;
  text: string;
}
export type Entry = { id: number } & (
  { kind: 'person' | 'assistant' | 'did' | 'problem'; text: string } | Progress | Card
);
type Content = Entry extends infer One ? (One extends Entry ? Omit<One, 'id'> : never) : never;

interface ChatState {
  open: boolean;
  entries: Entry[];
  /** What the assistant is told, which is not all of what is shown. */
  turns: ChatTurn[];
  /** Short names for messages and drafts, so that the assistant never handles real ids. */
  messages: Record<string, MessageSummary>;
  drafts: Record<string, string>;
  /** The assistant is at work, or a card waits for an answer. */
  busy: boolean;
  activity: string;
  /** Goes up when the person stops or starts anew. Answers to an older run are dropped. */
  run: number;
  setOpen: (open: boolean) => void;
  add: (entry: Content) => number;
  replace: (id: number, entry: Progress | Card) => void;
  setCard: (id: number, state: CardState, result?: string) => void;
  tell: (turn: ChatTurn) => void;
  stop: () => void;
  clear: () => void;
}

const FRESH = { entries: [], turns: [], messages: {}, drafts: {}, busy: false, activity: '' };

let nextId = 0;

// Remove visual feedback independently of model history, even with the panel closed.
function withoutTicks(entries: Entry[], id?: number): Entry[] {
  return entries
    .filter(
      (entry) =>
        (id !== undefined && entry.id !== id) ||
        !(entry.kind === 'did' || (entry.kind === 'step' && entry.state === 'done')),
    )
    .map((entry) =>
      entry.kind === 'card' && entry.showTick && (id === undefined || entry.id === id)
        ? { ...entry, showTick: false }
        : entry,
    );
}
function expireTick(id: number) {
  setTimeout(() => {
    useChat.setState((state) => ({ entries: withoutTicks(state.entries, id) }));
  }, 1250);
}

/** The conversation with the assistant. It is kept in memory only and ends with the application. */
export const useChat = create<ChatState>((set, get) => ({
  ...FRESH,
  open: false,
  run: 0,
  setOpen: (open) => set({ open, entries: open ? get().entries : withoutTicks(get().entries) }),
  add: (entry) => {
    const id = (nextId += 1);
    set({ entries: [...get().entries, { ...entry, id }] });
    if (entry.kind === 'did') expireTick(id);
    return id;
  },
  replace: (id, entry) => {
    set({ entries: get().entries.map((old) => (old.id === id ? { ...entry, id } : old)) });
    if (entry.kind === 'step' && entry.state === 'done') expireTick(id);
  },
  setCard: (id, state, result = '') => {
    set({
      entries: get().entries.map((entry) =>
        entry.id === id && entry.kind === 'card'
          ? { ...entry, state, result, showTick: state === 'done' }
          : entry,
      ),
    });
    if (state === 'done') expireTick(id);
  },
  tell: (turn) => set({ turns: [...get().turns, turn] }),
  stop: () =>
    set({
      entries: get().entries.map((entry) =>
        entry.kind === 'step' && entry.state === 'working'
          ? { ...entry, state: 'stopped', text: 'Stopped' }
          : entry,
      ),
      busy: false,
      activity: '',
      run: get().run + 1,
    }),
  clear: () => set({ ...FRESH, run: get().run + 1 }),
}));

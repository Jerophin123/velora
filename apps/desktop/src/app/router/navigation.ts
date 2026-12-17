import { create } from 'zustand';
import { useSettings } from '@/features/settings/useSettings';
import type { ListFilter } from '@/types/generated/ListFilter';
import type { MailView } from '@/types/generated/MailView';

export type Screen =
  | 'home'
  | 'mail'
  | 'followUps'
  | 'drafts'
  | 'scheduled'
  | 'attachments'
  | 'people'
  | 'newsletters'
  | 'timeline'
  | 'rules'
  | 'diagnostics'
  | 'settings';
export type SettingsSection =
  | 'accounts'
  | 'general'
  | 'workspace'
  | 'notifications'
  | 'shortcuts'
  | 'labels'
  | 'assistant'
  | 'security'
  | 'storage'
  | 'legal'
  | 'about';

interface NavigationState {
  /** Null until something is opened: then the start screen from the settings shows. */
  screen: Screen | null;
  section: SettingsSection;
  view: MailView;
  /** The open message, if any. */
  messageId: string | null;
  /** The person shown on the People screen. */
  person: string | null;
  /** Messages picked for an action on all of them. */
  selected: ReadonlySet<string>;
  query: string;
  filter: ListFilter;
  /** The form with search filters is open. */
  searching: boolean;
  focusSearch: boolean;
  /** Only the open message is on screen. */
  reading: boolean;
  openScreen: (screen: Screen) => void;
  openSettings: (section: SettingsSection) => void;
  openView: (view: MailView) => void;
  openSearch: (query?: string, filters?: boolean) => void;
  openPerson: (email: string | null) => void;
  openMessage: (id: string | null) => void;
  setReading: (reading: boolean) => void;
  select: (ids: Iterable<string>) => void;
  toggleSelected: (id: string) => void;
  setQuery: (query: string) => void;
  setFilter: (filter: ListFilter) => void;
  setSearching: (searching: boolean) => void;
}

const NONE: ReadonlySet<string> = new Set();

export const INBOX: MailView = { kind: 'unified', role: 'inbox' };
export const EVERYTHING: MailView = { kind: 'everything', accountId: null };

const FRESH = {
  messageId: null,
  selected: NONE,
  query: '',
  filter: 'all',
  searching: false,
  focusSearch: false,
  reading: false,
} as const;

export const useNavigation = create<NavigationState>((set) => ({
  ...FRESH,
  screen: null,
  section: 'accounts',
  view: INBOX,
  person: null,
  openScreen: (screen) => set({ screen, reading: false }),
  openSettings: (section) => set({ screen: 'settings', section, reading: false }),
  openView: (view) => set({ ...FRESH, screen: 'mail', view }),
  openSearch: (query = '', filters = false) =>
    set({
      ...FRESH,
      screen: 'mail',
      view: EVERYTHING,
      query,
      searching: filters,
      focusSearch: true,
    }),
  openPerson: (person) => set({ screen: 'people', person, reading: false }),
  openMessage: (messageId) =>
    set(messageId === null ? { messageId, reading: false } : { messageId }),
  setReading: (reading) => set({ reading }),
  select: (ids) => set({ selected: new Set(ids) }),
  toggleSelected: (id) =>
    set(({ selected }) => {
      const next = new Set(selected);
      if (!next.delete(id)) next.add(id);
      return { selected: next };
    }),
  setQuery: (query) => set({ query, selected: NONE }),
  setFilter: (filter) => set({ filter, selected: NONE }),
  setSearching: (searching) => set({ searching }),
}));

/** What is on screen now. */
export function useScreen(): Screen {
  const screen = useNavigation((state) => state.screen);
  const { startScreen } = useSettings();
  return screen ?? (startScreen === 'inbox' ? 'mail' : 'home');
}

import {
  Activity,
  CalendarClock,
  FileText,
  History,
  House,
  Mails,
  Newspaper,
  Paperclip,
  Reply,
  Sparkle,
  UsersRound,
  Workflow,
  type LucideIcon,
} from 'lucide-react';
import { ROLES, UNIFIED, sameView } from '@/features/mail/views';
import type { MailView } from '@/types/generated/MailView';
import { EVERYTHING, INBOX, useNavigation, type Screen } from './navigation';

export type PlaceGroup = 'main' | 'mail' | 'library' | 'more';

export interface Place {
  id: string;
  title: string;
  icon: LucideIcon;
  group: PlaceGroup;
  /** Cannot be taken out of the sidebar. */
  fixed?: boolean;
  target: { screen: Screen } | { view: MailView };
}

export const GROUPS: readonly { id: PlaceGroup; title: string | null }[] = [
  { id: 'main', title: null },
  { id: 'mail', title: 'Mail' },
  { id: 'library', title: 'Library' },
  { id: 'more', title: 'More' },
];

const view = (id: string, group: PlaceGroup, title: string): Place => {
  const entry = UNIFIED.find((entry) => entry.title === title)!;
  return { id, group, title, icon: entry.icon, target: { view: entry.view } };
};
const screen = (group: PlaceGroup, id: Screen, title: string, icon: LucideIcon): Place => ({
  id,
  group,
  title,
  icon,
  target: { screen: id },
});

/** Every place in the application. The sidebar, the palette and the settings all read this list. */
export const PLACES: readonly Place[] = [
  screen('main', 'home', 'Command Centre', House),
  {
    id: 'inbox',
    group: 'main',
    title: 'All inboxes',
    icon: ROLES.inbox.icon,
    fixed: true,
    target: { view: INBOX },
  },
  {
    id: 'priority',
    group: 'main',
    title: 'Priority',
    icon: Sparkle,
    target: { view: { kind: 'priority' } },
  },
  screen('main', 'followUps', 'Follow-ups', Reply),
  screen('mail', 'drafts', 'Drafts', FileText),
  screen('mail', 'scheduled', 'Scheduled', CalendarClock),
  view('snoozed', 'mail', 'Snoozed'),
  view('starred', 'mail', 'Starred'),
  view('sent', 'mail', 'Sent'),
  screen('library', 'attachments', 'Attachments', Paperclip),
  screen('library', 'people', 'People', UsersRound),
  screen('library', 'newsletters', 'Newsletters', Newspaper),
  screen('library', 'timeline', 'Timeline', History),
  view('archive', 'more', 'Archive'),
  { id: 'all', group: 'more', title: 'All mail', icon: Mails, target: { view: EVERYTHING } },
  view('junk', 'more', 'Spam'),
  view('trash', 'more', 'Trash'),
  screen('more', 'rules', 'Rules', Workflow),
  screen('more', 'diagnostics', 'Account diagnostics', Activity),
];

export function openPlace({ target }: Place) {
  const { openScreen, openView, openPerson } = useNavigation.getState();
  if ('view' in target) openView(target.view);
  else if (target.screen === 'people') openPerson(null);
  else openScreen(target.screen);
}

export const isAt = ({ target }: Place, screen: Screen, view: MailView) =>
  'view' in target
    ? screen === 'mail' &&
      (sameView(target.view, view) || (view.kind === 'category' && target.view === INBOX))
    : target.screen === screen;

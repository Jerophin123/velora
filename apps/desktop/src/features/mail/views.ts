import {
  Archive,
  Clock,
  Folder,
  FileText,
  Inbox,
  Mails,
  OctagonAlert,
  Send,
  Star,
  Trash2,
  type LucideIcon,
} from 'lucide-react';
import { categoryLabel } from './categories';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import type { Label } from '@/types/generated/Label';
import type { Mailbox } from '@/types/generated/Mailbox';
import type { MailboxRole } from '@/types/generated/MailboxRole';
import type { MailView } from '@/types/generated/MailView';

export const ROLES: Record<MailboxRole, { title: string; icon: LucideIcon }> = {
  inbox: { title: 'Inbox', icon: Inbox },
  drafts: { title: 'Drafts', icon: FileText },
  sent: { title: 'Sent', icon: Send },
  archive: { title: 'Archive', icon: Archive },
  all: { title: 'All mail', icon: Mails },
  junk: { title: 'Spam', icon: OctagonAlert },
  trash: { title: 'Trash', icon: Trash2 },
};

const unified = (role: MailboxRole) => ({
  view: { kind: 'unified', role } as MailView,
  title: ROLES[role].title,
  icon: ROLES[role].icon,
});

/** Views across all accounts, in the order of the sidebar. */
export const UNIFIED: readonly { view: MailView; title: string; icon: LucideIcon }[] = [
  { ...unified('inbox'), title: 'All inboxes' },
  { view: { kind: 'starred' }, title: 'Starred', icon: Star },
  { view: { kind: 'snoozed' }, title: 'Snoozed', icon: Clock },
  unified('sent'),
  unified('archive'),
  { view: { kind: 'everything', accountId: null }, title: 'All mail', icon: Mails },
  unified('junk'),
  unified('trash'),
];

export const sameView = (a: MailView, b: MailView) => JSON.stringify(a) === JSON.stringify(b);

/** Servers name their inbox "INBOX"; other mailboxes keep the name the person gave them. */
export const mailboxLabel = (mailbox: Mailbox) =>
  mailbox.role === 'inbox' ? 'Inbox' : mailbox.name;

export const mailboxIcon = (mailbox: Mailbox): LucideIcon =>
  mailbox.role ? ROLES[mailbox.role].icon : Folder;

const ORDER: MailboxRole[] = ['inbox', 'drafts', 'sent', 'archive', 'all', 'junk', 'trash'];

/** An account's mailboxes: the well-known ones first, then the person's own by name. */
export function sortMailboxes(mailboxes: Mailbox[]): Mailbox[] {
  const rank = ({ role }: Mailbox) => (role ? ORDER.indexOf(role) : ORDER.length);
  return mailboxes.toSorted((a, b) => rank(a) - rank(b) || a.path.localeCompare(b.path));
}

interface Names {
  accounts: AccountInfo[];
  mailboxes: Mailbox[];
  labels: Label[];
}

export function viewTitle(view: MailView, { accounts, mailboxes, labels }: Names): string {
  switch (view.kind) {
    case 'mailbox': {
      const mailbox = mailboxes.find(({ id }) => id === view.mailboxId);
      if (!mailbox) return 'Mailbox';
      const account = accounts.find((info) => info.account.id === mailbox.accountId);
      return mailbox.role === 'inbox' && account ? account.account.name : mailboxLabel(mailbox);
    }
    case 'label':
      return labels.find(({ id }) => id === view.labelId)?.name ?? 'Label';
    case 'priority':
      return 'Priority';
    case 'category':
      // The spam mailbox is another list.
      return view.category === 'spam' ? 'Spam in your inboxes' : categoryLabel(view.category);
    default:
      return UNIFIED.find((entry) => sameView(entry.view, view))?.title ?? 'Mail';
  }
}

/** Whether a view shows messages that the person sent, so that the recipients matter. */
export function isOutgoing(view: MailView, mailboxes: Mailbox[]): boolean {
  const role =
    view.kind === 'unified'
      ? view.role
      : view.kind === 'mailbox'
        ? mailboxes.find(({ id }) => id === view.mailboxId)?.role
        : null;
  return role === 'sent' || role === 'drafts';
}

/** Whether messages in a view are in the trash or the spam mailbox. */
export function viewRole(view: MailView, mailboxes: Mailbox[]): MailboxRole | null {
  if (view.kind === 'unified') return view.role;
  if (view.kind !== 'mailbox') return null;
  return mailboxes.find(({ id }) => id === view.mailboxId)?.role ?? null;
}

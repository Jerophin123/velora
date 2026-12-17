import { useQuery } from '@tanstack/react-query';
import { ChevronDown } from 'lucide-react';
import { useState } from 'react';
import { INBOX, useNavigation } from '@/app/router/navigation';
import { Menu, MenuItem } from '@/components/ui/Menu';
import { CATEGORIES, categoryLabel } from '@/features/mail/categories';
import { sameView } from '@/features/mail/views';
import { inboxKindsQuery, priorityUnreadQuery } from '@/lib/api/mail';
import type { Category } from '@/types/generated/Category';
import type { MailView } from '@/types/generated/MailView';

const SHOWN = CATEGORIES.slice(0, 2);
const REST = CATEGORIES.slice(2);

const TAB =
  'flex h-7 shrink-0 items-center gap-1 rounded-control px-2 text-small font-medium text-ink-soft transition duration-150 hover:bg-hover hover:text-ink aria-[current]:bg-selected aria-[current]:text-ink';

/** The kinds of mail in all inboxes. Each is a view of the same messages; nothing is moved. */
export function CategoryTabs({ view }: { view: MailView }) {
  const openView = useNavigation((state) => state.openView);
  const { data: unread = 0 } = useQuery(priorityUnreadQuery);
  const { data: kinds = [] } = useQuery(inboxKindsQuery);
  const unreadOf = (category: Category) =>
    kinds.find((kind) => kind.category === category)?.unread ?? 0;
  const [anchor, setAnchor] = useState<HTMLButtonElement | null>(null);
  const [open, setOpen] = useState(false);
  const current = view.kind === 'category' ? view.category : null;
  const other = REST.some(({ value }) => value === current) ? current : null;

  const tab = (target: MailView, label: string, count = 0) => (
    <button
      key={label}
      type="button"
      aria-current={sameView(target, view) ? 'true' : undefined}
      aria-label={count > 0 ? `${label}, ${count} unread` : label}
      onClick={() => openView(target)}
      className={TAB}
    >
      {label}
      {count > 0 && <span className="text-accent tabular-nums">{count}</span>}
    </button>
  );
  return (
    <div role="group" aria-label="Kinds of mail" className="mt-2.5 -ml-2 flex flex-wrap gap-0.5">
      {tab(INBOX, 'Everything')}
      {tab({ kind: 'priority' }, 'Priority', unread)}
      {SHOWN.map(({ value, label }) =>
        tab({ kind: 'category', category: value }, label, unreadOf(value)),
      )}
      <button
        ref={setAnchor}
        type="button"
        aria-haspopup="menu"
        aria-expanded={open}
        aria-current={other ? 'true' : undefined}
        onClick={() => setOpen(!open)}
        className={TAB}
      >
        {other ? categoryLabel(other) : 'More'}
        <ChevronDown size={13} aria-hidden />
      </button>
      {open && (
        <Menu label="More kinds of mail" anchor={anchor} onClose={() => setOpen(false)}>
          {REST.map(({ value, label, icon }) => (
            <MenuItem
              key={value}
              icon={icon}
              detail={
                unreadOf(value) > 0 ? `${unreadOf(value).toLocaleString()} unread` : undefined
              }
              onSelect={() => {
                setOpen(false);
                openView({ kind: 'category', category: value });
              }}
            >
              {label}
            </MenuItem>
          ))}
        </Menu>
      )}
    </div>
  );
}

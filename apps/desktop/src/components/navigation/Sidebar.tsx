import { useQuery } from '@tanstack/react-query';
import {
  ChevronRight,
  EyeOff,
  Keyboard,
  MessagesSquare,
  PanelLeftClose,
  PanelLeftOpen,
  PenLine,
  Pin,
  PinOff,
  Search,
  Settings,
  Tag,
} from 'lucide-react';
import { Fragment, useState, type MouseEvent, type ReactNode } from 'react';
import { useNavigation, useScreen } from '@/app/router/navigation';
import { GROUPS, isAt, openPlace, PLACES, type Place } from '@/app/router/places';
import { desktopWindow } from '@/lib/tauri/window';
import { Logo } from '@/components/layout/Logo';
import { Button } from '@/components/ui/Button';
import { IconButton } from '@/components/ui/IconButton';
import { Menu, MenuItem } from '@/components/ui/Menu';
import { Tooltip } from '@/components/ui/Tooltip';
import { ProviderMark } from '@/features/accounts/ProviderLogo';
import { statusOf } from '@/features/accounts/status';
import { useChat } from '@/features/chat/chatStore';
import { useCompose } from '@/features/compose/composeStore';
import { FocusCard, FocusMenu } from '@/features/focus/FocusMenu';
import type { FocusMode } from '@/features/focus/focusMode';
import { mailboxIcon, mailboxLabel, sameView, sortMailboxes } from '@/features/mail/views';
import { useSettings, useUpdateSettings } from '@/features/settings/useSettings';
import { UpdateNotice } from '@/features/updates/UpdateNotice';
import { useNow } from '@/hooks/useNow';
import { keyLabel, useKeys } from '@/features/shortcuts/shortcuts';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import {
  accountsQuery,
  draftsQuery,
  followUpsQuery,
  labelsQuery,
  mailboxesQuery,
  priorityUnreadQuery,
} from '@/lib/api/mail';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import type { Mailbox } from '@/types/generated/Mailbox';
import type { MailView } from '@/types/generated/MailView';

interface SidebarProps {
  focus: FocusMode;
  onShowShortcuts: () => void;
}

/** What a right click on an entry offers. */
interface EntryMenu {
  at: DOMRect;
  items: (close: () => void) => ReactNode;
}

const ICON = { size: 17, strokeWidth: 1.75, 'aria-hidden': true } as const;
const SMALL = { ...ICON, size: 15 } as const;

export function Sidebar({ focus, onShowShortcuts }: SidebarProps) {
  const settings = useSettings();
  const update = useUpdateSettings();
  const keys = useKeys();
  const screen = useScreen();
  const { view, openScreen, openView, openSearch } = useNavigation();
  const start = useCompose((state) => state.start);
  const chat = useChat();
  const { data: accounts = [] } = useQuery(accountsQuery);
  const { data: mailboxes = [] } = useQuery(mailboxesQuery);
  const { data: labels = [] } = useQuery(labelsQuery);
  const badges = useBadges(mailboxes);
  const narrow = useMediaQuery('(max-width: 899px)');
  const rail = narrow || settings.sidebarCollapsed;
  const [menu, setMenu] = useState<EntryMenu | null>(null);

  const { sidebarHidden: hidden, sidebarFolded: folded, pinnedMailboxes: pinned } = settings;
  const isFolded = (id: string) => folded.includes(id);
  const fold = (id: string) =>
    update({
      sidebarFolded: isFolded(id) ? folded.filter((other) => other !== id) : [...folded, id],
    });
  const onMenu = (items: EntryMenu['items']) => (event: MouseEvent) => {
    event.preventDefault();
    const box = event.currentTarget.getBoundingClientRect();
    // The menu key has no position of its own.
    const at = event.detail === 0 ? box : new DOMRect(event.clientX, event.clientY, 0, 0);
    setMenu({ at, items });
  };

  const placeItem = (place: Place) => (
    <NavItem
      key={place.id}
      rail={rail}
      label={place.title}
      icon={<place.icon {...ICON} />}
      active={isAt(place, screen, view)}
      onClick={() => openPlace(place)}
      {...badges[place.id]}
      {...(!place.fixed && {
        onContextMenu: onMenu((close) => (
          <MenuItem
            icon={EyeOff}
            onSelect={() => {
              close();
              update({ sidebarHidden: [...hidden, place.id] });
            }}
          >
            Hide from the sidebar
          </MenuItem>
        )),
      })}
    />
  );
  const mailboxItem = (mailbox: Mailbox, depth = 0) => {
    const Icon = mailboxIcon(mailbox);
    const target: MailView = { kind: 'mailbox', mailboxId: mailbox.id };
    const isPinned = pinned.includes(mailbox.id);
    const quiet = mailbox.role === 'trash' || mailbox.role === 'drafts';
    return (
      <NavItem
        key={mailbox.id}
        rail={rail}
        label={mailboxLabel(mailbox)}
        icon={<Icon {...SMALL} />}
        count={quiet ? 0 : mailbox.unread}
        depth={depth}
        active={screen === 'mail' && sameView(view, target)}
        onClick={() => openView(target)}
        onContextMenu={onMenu((close) => (
          <MenuItem
            icon={isPinned ? PinOff : Pin}
            onSelect={() => {
              close();
              const others = pinned.filter((id) => id !== mailbox.id);
              update({ pinnedMailboxes: isPinned ? others : [...others, mailbox.id] });
            }}
          >
            {isPinned ? 'Do not keep at the top' : 'Keep at the top'}
          </MenuItem>
        ))}
      />
    );
  };

  const shown = PLACES.filter((place) => !hidden.includes(place.id));
  const atTop = pinned.flatMap((id) => mailboxes.find((mailbox) => mailbox.id === id) ?? []);

  // Directly below Mail, because most people look for one of their mailboxes there.
  const mailboxGroups = (
    <>
      {atTop.length > 0 && !rail && (
        <Group title="Kept at hand" folded={isFolded('pinned')} onFold={() => fold('pinned')}>
          {atTop.map((mailbox) => mailboxItem(mailbox))}
        </Group>
      )}
      {accounts.length > 0 && (
        <Group
          tour="accounts"
          title={rail ? undefined : 'Accounts'}
          folded={!rail && isFolded('accounts')}
          onFold={() => fold('accounts')}
        >
          {accounts.map((info) => (
            <AccountEntry
              key={info.account.id}
              info={info}
              rail={rail}
              mailboxes={mailboxes.filter((box) => box.accountId === info.account.id)}
              item={mailboxItem}
            />
          ))}
        </Group>
      )}
    </>
  );

  return (
    <nav
      aria-label="Main"
      data-rail={rail || undefined}
      className="flex w-[224px] shrink-0 flex-col overflow-hidden rounded-panel bg-sheet px-2.5 py-3 shadow-panel data-rail:w-[56px] data-rail:items-center data-rail:px-2"
    >
      {!desktopWindow && (
        <div className="mb-4 flex h-8 w-full shrink-0 items-center justify-between pl-2 in-data-rail:justify-center in-data-rail:pl-0">
          <span className="flex items-center gap-2.5">
            <Logo />
            {!rail && <span className="font-semibold tracking-[0.14em]">VELORA</span>}
          </span>
          {!rail && (
            <IconButton
              icon={PanelLeftClose}
              label="Collapse sidebar"
              onClick={() => update({ sidebarCollapsed: true })}
            />
          )}
        </div>
      )}

      <div className="mb-4 flex w-full shrink-0 items-center gap-1.5 in-data-rail:flex-col">
        {rail ? (
          <IconButton
            icon={PenLine}
            label="Write a message"
            shortcut={keyLabel(keys.compose)}
            tooltipSide="right"
            data-tour="write"
            className="bg-accent text-accent-ink! hover:bg-accent! hover:brightness-110"
            onClick={() => void start('new')}
          />
        ) : (
          <Button
            variant="primary"
            className="shine h-9 flex-1"
            data-tour="write"
            onClick={() => void start('new')}
          >
            <PenLine size={16} strokeWidth={1.75} aria-hidden />
            Write
          </Button>
        )}
        <IconButton
          icon={Search}
          label="Search all mail"
          shortcut={keyLabel(keys.searchAll)}
          data-tour="search"
          className={rail ? '' : 'size-9!'}
          onClick={() => openSearch()}
        />
        <IconButton
          icon={MessagesSquare}
          label="Ask VELORA"
          shortcut={keyLabel(keys.ask)}
          data-tour="ask"
          aria-pressed={chat.open}
          className={`aria-pressed:bg-selected aria-pressed:text-ink ${rail ? '' : 'size-9!'}`}
          onClick={() => chat.setOpen(!chat.open)}
        />
      </div>

      {/* Only the places scroll. What is above and below them stays in reach. */}
      <div className="-mx-2.5 min-h-0 flex-1 overflow-x-hidden overflow-y-auto px-2.5 pb-2 in-data-rail:mx-0 in-data-rail:px-0 in-data-rail:[scrollbar-width:none]">
        {focus.active ? (
          <>
            {!rail && <FocusCard focus={focus} />}
            <Group>
              {PLACES.filter(({ id }) => id === 'priority' || id === 'inbox')
                .toReversed()
                .map(placeItem)}
            </Group>
          </>
        ) : (
          <>
            {GROUPS.map(({ id, title }) => {
              const places = shown.filter((place) => place.group === id);
              return (
                <Fragment key={id}>
                  {places.length > 0 && (
                    // The icons of the rail have no room for titles, so it leaves folded groups out.
                    <Group
                      tour={id === GROUPS[0]?.id ? 'places' : undefined}
                      title={rail ? undefined : (title ?? undefined)}
                      folded={title !== null && isFolded(id)}
                      onFold={() => fold(id)}
                    >
                      {places.map(placeItem)}
                    </Group>
                  )}
                  {id === 'mail' && mailboxGroups}
                </Fragment>
              );
            })}
            {labels.length > 0 && !rail && (
              <Group title="Labels" folded={isFolded('labels')} onFold={() => fold('labels')}>
                {labels.map((label) => {
                  const target: MailView = { kind: 'label', labelId: label.id };
                  return (
                    <NavItem
                      key={label.id}
                      rail={false}
                      label={label.name}
                      icon={<Tag {...SMALL} />}
                      active={screen === 'mail' && sameView(view, target)}
                      onClick={() => openView(target)}
                    />
                  );
                })}
              </Group>
            )}
          </>
        )}
      </div>

      <UpdateNotice rail={rail} />
      <div
        data-tour="tools"
        className="-mx-2.5 flex shrink-0 items-center gap-1 border-t border-line px-2.5 pt-2.5 in-data-rail:mx-0 in-data-rail:flex-col in-data-rail:px-0"
      >
        {focus.active && rail ? (
          <IconButton
            icon={EyeOff}
            label="End Focus Mode"
            tooltipSide="right"
            onClick={focus.stop}
          />
        ) : (
          !focus.active && <FocusMenu focus={focus} />
        )}
        <IconButton
          icon={Settings}
          label="Settings"
          shortcut={keyLabel(keys.settings)}
          aria-current={screen === 'settings' ? 'page' : undefined}
          className="aria-[current]:bg-selected aria-[current]:text-ink"
          onClick={() => openScreen('settings')}
        />
        <IconButton
          icon={Keyboard}
          label="Shortcuts"
          shortcut={keyLabel(keys.shortcuts)}
          onClick={onShowShortcuts}
        />
        {desktopWindow && !rail && (
          <IconButton
            icon={PanelLeftClose}
            label="Collapse sidebar"
            className="ml-auto"
            onClick={() => update({ sidebarCollapsed: true })}
          />
        )}
        {settings.sidebarCollapsed && !narrow && (
          <IconButton
            icon={PanelLeftOpen}
            label="Expand sidebar"
            tooltipSide="right"
            onClick={() => update({ sidebarCollapsed: false })}
          />
        )}
      </div>
      {menu && (
        <Menu label="Sidebar entry" anchor={menu.at} onClose={() => setMenu(null)}>
          {menu.items(() => setMenu(null))}
        </Menu>
      )}
    </nav>
  );
}

type Badge = Pick<NavItemProps, 'count' | 'counted' | 'detail'>;

/** What the places count, from stored mail. */
function useBadges(mailboxes: Mailbox[]): Record<string, Badge> {
  const { data: drafts = [] } = useQuery(draftsQuery);
  const { data: priority = 0 } = useQuery(priorityUnreadQuery);
  const { data: followUps } = useQuery(followUpsQuery);
  const inbox = mailboxes
    .filter((mailbox) => mailbox.role === 'inbox')
    .reduce((sum, mailbox) => sum + mailbox.unread, 0);
  const unsent = drafts.filter((draft) => draft.state === 'failed' || draft.state === 'uncertain');
  const scheduled = drafts.filter((draft) => draft.state === 'queued');
  const now = useNow();
  const due = followUps?.open.filter((followUp) => followUp.dueAt <= now) ?? [];
  return {
    inbox: { count: inbox },
    priority: { count: priority },
    followUps: { count: due.length, counted: 'due' },
    scheduled: { count: scheduled.length, counted: 'waiting' },
    drafts: { detail: unsent.length > 0 ? `${unsent.length} not sent` : undefined },
  };
}

interface AccountEntryProps {
  info: AccountInfo;
  rail: boolean;
  mailboxes: Mailbox[];
  item: (mailbox: Mailbox, depth?: number) => ReactNode;
}

/** An account leads to its inbox. Its other mailboxes unfold below it. */
function AccountEntry({ info, rail, mailboxes, item }: AccountEntryProps) {
  const screen = useScreen();
  const { view, openView } = useNavigation();
  const [expanded, setExpanded] = useState(false);
  const { account } = info;
  const inbox = mailboxes.find((mailbox) => mailbox.role === 'inbox');
  const target: MailView = { kind: 'mailbox', mailboxId: inbox?.id ?? '' };
  const { label, tone } = statusOf(info);
  const mark = (
    <span className="relative grid size-[17px] place-items-center text-[11px] font-semibold text-accent uppercase">
      {account.provider === 'custom' ? (
        account.name.charAt(0)
      ) : (
        <ProviderMark provider={account.provider} size={15} />
      )}
      {(tone === 'bad' || tone === 'quiet') && (
        <span className="absolute -right-0.5 -bottom-0.5 size-1.5 rounded-full bg-danger" />
      )}
    </span>
  );
  const others = sortMailboxes(mailboxes.filter((mailbox) => mailbox.role !== 'inbox'));
  return (
    <>
      <div className="relative w-full in-data-rail:w-auto" title={label}>
        <NavItem
          rail={rail}
          label={account.name}
          icon={mark}
          count={inbox?.unread ?? 0}
          active={screen === 'mail' && sameView(view, target)}
          onClick={() => openView(target)}
          roomForArrow={others.length > 0}
        />
        {!rail && others.length > 0 && (
          <button
            type="button"
            aria-label={`Mailboxes of ${account.name}, ${label}`}
            aria-expanded={expanded}
            onClick={() => setExpanded(!expanded)}
            className="absolute top-0 right-0 grid h-8 w-7 place-items-center rounded-control text-ink-faint hover:text-ink"
          >
            <ChevronRight
              size={14}
              aria-hidden
              className={expanded ? 'rotate-90 transition' : 'transition'}
            />
          </button>
        )}
      </div>
      {!rail && expanded && others.map((mailbox) => item(mailbox, mailbox.path.split('/').length))}
    </>
  );
}

interface GroupProps {
  title?: string | undefined;
  folded?: boolean;
  onFold?: () => void;
  /** Where the tour of VELORA points. */
  tour?: string | undefined;
  children: ReactNode;
}

function Group({ title, folded = false, onFold, tour, children }: GroupProps) {
  return (
    <div data-tour={tour} className="mb-3 w-full shrink-0 last:mb-0">
      {title && (
        <h2>
          <button
            type="button"
            aria-expanded={!folded}
            onClick={onFold}
            className="group flex h-7 w-full items-center gap-1 rounded-control px-2.5 text-small text-ink-faint hover:text-ink"
          >
            {title}
            <ChevronRight
              size={12}
              aria-hidden
              className={`opacity-0 transition group-hover:opacity-100 group-focus-visible:opacity-100 group-aria-[expanded=false]:opacity-100 ${folded ? '' : 'rotate-90'}`}
            />
          </button>
        </h2>
      )}
      {!folded && <div className="flex flex-col gap-px in-data-rail:items-center">{children}</div>}
    </div>
  );
}

interface NavItemProps {
  rail: boolean;
  label: string;
  icon: ReactNode;
  count?: number;
  /** What the count counts. */
  counted?: string;
  detail?: string | undefined;
  depth?: number;
  active?: boolean;
  /** Keeps the label clear of the arrow that unfolds an account. */
  roomForArrow?: boolean;
  onClick: () => void;
  onContextMenu?: (event: MouseEvent) => void;
}

function NavItem({
  rail,
  label,
  icon,
  count = 0,
  detail,
  depth = 0,
  roomForArrow = false,
  ...props
}: NavItemProps) {
  const name = [label, count > 0 && `${count} ${props.counted ?? 'unread'}`, detail]
    .filter(Boolean)
    .join(', ');
  const button = (
    <button
      type="button"
      aria-label={name}
      aria-current={props.active ? 'page' : undefined}
      onClick={props.onClick}
      onContextMenu={props.onContextMenu}
      style={depth > 0 ? { paddingLeft: 10 + Math.min(depth, 5) * 12 } : undefined}
      data-arrow={(roomForArrow && !rail) || undefined}
      className="relative flex h-8 w-full items-center gap-2.5 rounded-control px-2.5 data-arrow:pr-7 text-ink-soft transition duration-150 in-data-rail:w-9 in-data-rail:justify-center in-data-rail:px-0 hover:bg-hover hover:text-ink aria-[current]:bg-selected aria-[current]:font-medium aria-[current]:text-ink"
    >
      <span className="nav-icon grid size-[18px] shrink-0 place-items-center">{icon}</span>
      {!rail && <span className="truncate">{label}</span>}
      {!rail && detail && <span className="ml-auto shrink-0 text-small text-danger">{detail}</span>}
      {count > 0 &&
        (rail ? (
          <span className="absolute top-1 right-1 size-1.5 rounded-full bg-accent" />
        ) : (
          // Leaves room for the arrow that unfolds an account.
          <span
            key={count}
            className="count-pop mr-4 ml-auto shrink-0 in-data-arrow:mr-0 text-small font-medium text-accent tabular-nums"
          >
            {count.toLocaleString()}
          </span>
        ))}
    </button>
  );
  return rail ? (
    <Tooltip label={name} side="right">
      {button}
    </Tooltip>
  ) : (
    button
  );
}

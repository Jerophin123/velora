import { useQuery, useQueryClient } from '@tanstack/react-query';
import { clsx } from 'clsx';
import { useEffect, useId, useRef, useState } from 'react';
import { useNavigation, useScreen, type SettingsSection } from '@/app/router/navigation';
import { openPlace, PLACES } from '@/app/router/places';
import { useCompose } from '@/features/compose/composeStore';
import { useChat } from '@/features/chat/chatStore';
import { useGenerate } from '@/features/generate/generateStore';
import { useActions } from '@/features/mail/useActions';
import { mailboxLabel } from '@/features/mail/views';
import { minutesLabel, type FocusMode } from '@/features/focus/focusMode';
import { updateQuery } from '@/features/updates/useUpdates';
import { useUpdateSettings } from '@/features/settings/useSettings';
import { accountsQuery, labelsQuery, mailboxesQuery, messageQuery } from '@/lib/api/mail';
import { followUpChoices } from '@/lib/utilities/times';

interface Entry {
  name: string;
  group: string;
  run: () => void;
}

const SECTIONS: readonly [SettingsSection, string][] = [
  ['accounts', 'Accounts'],
  ['general', 'General settings'],
  ['workspace', 'Workspace, sorting and sidebar'],
  ['notifications', 'Notifications and quiet hours'],
  ['shortcuts', 'Change keyboard shortcuts'],
  ['labels', 'Labels'],
  ['assistant', 'Assistant'],
  ['security', 'Encryption and privacy'],
  ['storage', 'Storage, backup and diagnostics'],
  ['legal', 'Privacy, terms and licences'],
  ['about', 'About VELORA'],
];

interface CommandPaletteProps {
  focus: FocusMode;
  onClose: () => void;
  onSync: () => void;
  onShowShortcuts: () => void;
}

/** A searchable list of everything the application can do. */
export function CommandPalette(props: CommandPaletteProps) {
  const { onClose } = props;
  const listId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const list = useRef<HTMLUListElement>(null);
  const [typed, setTyped] = useState('');
  const [chosen, setChosen] = useState(0);
  const entries = useEntries(props);

  useEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);
  useEffect(() => {
    list.current?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: 'nearest' });
  }, [chosen, typed]);

  const words = typed.toLowerCase().split(/\s+/).filter(Boolean);
  const matches = entries.filter((entry) => {
    const text = `${entry.group} ${entry.name}`.toLowerCase();
    return words.every((word) => text.includes(word));
  });
  // Whatever was typed can always be searched for.
  if (words.length > 0) {
    matches.push({
      name: `Search all mail for “${typed.trim()}”`,
      group: 'Search',
      run: () => useNavigation.getState().openSearch(typed.trim()),
    });
  }

  const run = (entry: Entry | undefined) => {
    if (!entry) return;
    onClose();
    entry.run();
  };

  return (
    <dialog
      ref={dialog}
      aria-label="Commands"
      onCancel={(event) => {
        event.preventDefault();
        onClose();
      }}
      onClick={(event) => event.target === event.currentTarget && onClose()}
      className="dialog-in mx-auto mt-[14vh] mb-auto w-[min(560px,calc(100vw-32px))] overflow-hidden glass rounded-panel bg-raised text-ink shadow-float backdrop:bg-[#0b0e1366] backdrop:backdrop-blur-[3px]"
    >
      <input
        autoFocus
        type="text"
        role="combobox"
        aria-expanded
        aria-controls={listId}
        aria-activedescendant={matches[chosen] && `${listId}-${chosen}`}
        aria-label="What do you want to do?"
        placeholder="What do you want to do?"
        value={typed}
        onChange={(event) => {
          setTyped(event.target.value);
          setChosen(0);
        }}
        onKeyDown={(event) => {
          if (event.key === 'Enter') run(matches[chosen]);
          else if (event.key === 'ArrowDown') setChosen(Math.min(chosen + 1, matches.length - 1));
          else if (event.key === 'ArrowUp') setChosen(Math.max(chosen - 1, 0));
          else return;
          event.preventDefault();
        }}
        className="h-13 w-full border-b border-line bg-transparent px-5 text-read placeholder:text-ink-faint focus:outline-none"
      />
      <ul
        ref={list}
        id={listId}
        role="listbox"
        aria-label="Commands"
        className="max-h-[min(380px,50vh)] overflow-y-auto p-2"
      >
        {matches.map((entry, index) => (
          <li
            key={`${entry.group}/${entry.name}`}
            id={`${listId}-${index}`}
            role="option"
            aria-selected={index === chosen}
            onPointerMove={() => setChosen(index)}
            onClick={() => run(entry)}
            className={clsx(
              'flex h-9 items-center gap-4 rounded-control px-3',
              index === chosen && 'bg-selected',
            )}
          >
            <span className="truncate">{entry.name}</span>
            <span className="ml-auto shrink-0 text-small text-ink-faint">{entry.group}</span>
          </li>
        ))}
      </ul>
    </dialog>
  );
}

function useEntries({ focus, onSync, onShowShortcuts }: CommandPaletteProps): Entry[] {
  const { openView, openSettings, openSearch, messageId } = useNavigation();
  const screen = useScreen();
  const { data: open } = useQuery({
    ...messageQuery(messageId ?? ''),
    enabled: messageId !== null,
  });
  const client = useQueryClient();
  const start = useCompose((state) => state.start);
  const updateSettings = useUpdateSettings();
  const actions = useActions();
  const { data: mailboxes = [] } = useQuery(mailboxesQuery);
  const { data: accounts = [] } = useQuery(accountsQuery);
  const { data: labels = [] } = useQuery(labelsQuery);

  const entry = (group: string, name: string, run: () => void): Entry => ({ group, name, run });
  const entries: Entry[] = [];
  if (messageId && screen === 'mail') {
    const ids = [messageId];
    const { detail } = open ?? {};
    if (detail) {
      for (const { label, at } of followUpChoices(new Date())) {
        const name = `Remind me: ${label.toLowerCase()}`;
        entries.push(entry('Message', name, () => void actions.remind([detail], at.getTime())));
      }
    }
    entries.push(
      entry('Message', 'Reply', () => void start('reply', messageId)),
      entry('Message', 'Reply to all', () => void start('replyAll', messageId)),
      entry('Message', 'Forward', () => void start('forward', messageId)),
      entry('Message', 'Archive', () => void actions.archive(ids)),
      entry('Message', 'Move to trash', () => void actions.trash(ids)),
      entry('Message', 'Mark as spam', () => void actions.junk(ids)),
      entry('Message', 'Move to inbox', () => void actions.toInbox(ids)),
    );
  }
  entries.push(
    entry('Action', 'Write a message', () => void start('new')),
    entry('Action', 'Generate an email from a description', () =>
      useGenerate.getState().setOpen(true),
    ),
    entry('Action', 'Ask VELORA', () => useChat.getState().setOpen(true)),
    entry('Action', 'Check for mail', onSync),
    entry('Action', 'Search with filters', () => openSearch('', true)),
    ...(focus.active
      ? [entry('Focus Mode', 'End Focus Mode', focus.stop)]
      : [25, 50, 120].map((minutes) =>
          entry('Focus Mode', `Focus for ${minutesLabel(minutes)}`, () => focus.start(minutes)),
        )),
    entry('Action', 'Look for updates of VELORA', () => {
      openSettings('about');
      // The page shows how it went.
      void client.prefetchQuery({ ...updateQuery, staleTime: 0 });
    }),
    entry('Action', 'Show keyboard shortcuts', onShowShortcuts),
    entry('Appearance', 'Use the system theme', () => updateSettings({ theme: 'system' })),
    entry('Appearance', 'Use the light theme', () => updateSettings({ theme: 'light' })),
    entry('Appearance', 'Use the dark theme', () => updateSettings({ theme: 'dark' })),
    ...PLACES.map((place) => entry('Go to', place.title, () => openPlace(place))),
  );
  for (const [section, name] of SECTIONS) {
    entries.push(entry('Settings', name, () => openSettings(section)));
  }
  for (const label of labels) {
    const view = { kind: 'label', labelId: label.id } as const;
    entries.push(entry('Label', label.name, () => openView(view)));
  }
  for (const mailbox of mailboxes) {
    const account = accounts.find((info) => info.account.id === mailbox.accountId);
    const view = { kind: 'mailbox', mailboxId: mailbox.id } as const;
    entries.push(
      entry(account?.account.name ?? 'Mailbox', mailboxLabel(mailbox), () => openView(view)),
    );
  }
  return entries;
}

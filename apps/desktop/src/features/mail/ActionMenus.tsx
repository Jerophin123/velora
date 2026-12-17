import { useQuery, useQueryClient } from '@tanstack/react-query';
import { AlarmClock, Clock, FolderInput, Tag } from 'lucide-react';
import { useState } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { MenuItem, MenuLine } from '@/components/ui/Menu';
import { MenuButton } from '@/components/ui/MenuButton';
import { TimeMenu } from '@/components/ui/TimeMenu';
import { keyLabel, useKeys } from '@/features/shortcuts/shortcuts';
import { attempt } from '@/lib/api/attempt';
import { FOLLOW_UPS, followUpsOfQuery, labelsQuery, mailboxesQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { followUpChoices } from '@/lib/utilities/times';
import type { MessageSummary } from '@/types/generated/MessageSummary';
import type { Actions } from './useActions';
import { mailboxIcon, mailboxLabel, sortMailboxes } from './views';

export type OpenMenu = 'move' | 'label' | 'snooze' | 'followUp' | null;

interface ActionMenusProps {
  messages: MessageSummary[];
  actions: Actions;
  open: OpenMenu;
  onOpen: (menu: OpenMenu) => void;
}

/** Snooze, remind, move and label, for one message or several. */
export function ActionMenus({ messages, actions, open, onOpen }: ActionMenusProps) {
  const keys = useKeys();
  const control = (menu: Exclude<OpenMenu, null>) => ({
    shortcut: keyLabel(keys[menu]),
    open: open === menu,
    onOpenChange: (isOpen: boolean) => onOpen(isOpen ? menu : null),
  });
  return (
    <>
      <MenuButton icon={Clock} label="Snooze" {...control('snooze')}>
        {(close) => <SnoozeChoices messages={messages} actions={actions} close={close} />}
      </MenuButton>
      <MenuButton icon={AlarmClock} label="Remind me" {...control('followUp')}>
        {(close) => <FollowUpChoices messages={messages} actions={actions} close={close} />}
      </MenuButton>
      <MenuButton
        icon={FolderInput}
        label="Move to"
        disabled={!sameAccount(messages)}
        {...control('move')}
      >
        {(close) => <MailboxChoices messages={messages} actions={actions} close={close} />}
      </MenuButton>
      <MenuButton icon={Tag} label="Labels" {...control('label')}>
        {(close) => <LabelChoices messages={messages} actions={actions} close={close} />}
      </MenuButton>
    </>
  );
}

/** A message cannot move to another account. */
export const sameAccount = (messages: MessageSummary[]) =>
  new Set(messages.map((message) => message.accountId)).size === 1;

export interface ChoicesProps {
  messages: MessageSummary[];
  actions: Actions;
  close: () => void;
}

const idsOf = (messages: MessageSummary[]) => messages.map((message) => message.id);

export function SnoozeChoices({ messages, actions, close }: ChoicesProps) {
  const choose = (until: number | null) => {
    close();
    void actions.snooze(idsOf(messages), until);
  };
  return (
    <>
      {messages.some((message) => message.snoozedUntil !== null) && (
        <>
          <MenuItem onSelect={() => choose(null)}>Return now</MenuItem>
          <MenuLine />
        </>
      )}
      <TimeMenu action="Snooze" onChoose={choose} />
    </>
  );
}

export function FollowUpChoices({ messages, actions, close }: ChoicesProps) {
  const client = useQueryClient();
  const only = messages.length === 1 ? messages[0] : undefined;
  const { data = [] } = useQuery({
    ...followUpsOfQuery(only?.id ?? ''),
    enabled: only !== undefined && only.followUpAt !== null,
  });
  const [now] = useState(() => new Date());
  const open = data.find(({ messageId, state }) => messageId === only?.id && state === 'open');
  const then = (work: Promise<unknown>) => {
    close();
    void attempt(work).then(() => refresh(client, ...FOLLOW_UPS));
  };
  const waiting = messages.every(actions.isOwn);
  return (
    <>
      <p className="max-w-[280px] px-2.5 pt-1 pb-2 text-small text-pretty text-ink-faint">
        {waiting
          ? 'Reminds you if nobody has answered by then.'
          : 'Reminds you to answer. Answering completes it.'}
      </p>
      {open && (
        <>
          <MenuItem onSelect={() => then(call('follow_up_resolve', { id: open.id, done: true }))}>
            Mark as done
          </MenuItem>
          <MenuItem onSelect={() => then(call('follow_up_delete', { id: open.id }))}>
            Remove the reminder
          </MenuItem>
          <MenuLine />
        </>
      )}
      <TimeMenu
        action="Remind me"
        choices={followUpChoices(now)}
        onChoose={(at) => {
          close();
          void actions.remind(messages, at);
        }}
      />
    </>
  );
}

export function MailboxChoices({ messages, actions, close }: ChoicesProps) {
  const { data = [] } = useQuery(mailboxesQuery);
  const [typed, setTyped] = useState('');
  const accountId = messages[0]?.accountId;
  const current = messages.length === 1 ? (messages[0]?.mailboxIds ?? []) : [];
  const mailboxes = sortMailboxes(data.filter((box) => box.accountId === accountId));
  const choices = mailboxes.filter(
    (box) => !current.includes(box.id) && box.path.toLowerCase().includes(typed.toLowerCase()),
  );
  const choose = (box: (typeof choices)[number]) => {
    close();
    void actions.move(idsOf(messages), box.id, mailboxLabel(box));
  };
  return (
    <>
      {mailboxes.length > 8 && (
        <input
          type="text"
          aria-label="Find a mailbox"
          placeholder="Find a mailbox"
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
          onKeyDown={(event) => {
            const first = choices[0];
            if (event.key === 'Enter' && first) choose(first);
          }}
          className="mb-1 h-8 w-full rounded-[6px] bg-hover px-2.5 placeholder:text-ink-faint focus:outline-none"
        />
      )}
      {choices.map((box) => (
        <MenuItem key={box.id} icon={mailboxIcon(box)} onSelect={() => choose(box)}>
          {box.role ? mailboxLabel(box) : box.path}
        </MenuItem>
      ))}
      {choices.length === 0 && <p className="px-2.5 py-1.5 text-ink-faint">No mailbox found.</p>}
    </>
  );
}

export function LabelChoices({ messages, actions, close }: ChoicesProps) {
  const { data: labels = [] } = useQuery(labelsQuery);
  const openSettings = useNavigation((state) => state.openSettings);
  return (
    <>
      {labels.map((label) => {
        const on = messages.every((message) => message.labels.includes(label.id));
        return (
          <MenuItem
            key={label.id}
            checked={on}
            onSelect={() => void actions.label(idsOf(messages), label.id, !on)}
          >
            {label.name}
          </MenuItem>
        );
      })}
      {labels.length > 0 && <MenuLine />}
      <MenuItem
        onSelect={() => {
          close();
          openSettings('labels');
        }}
      >
        {labels.length > 0 ? 'Edit labels…' : 'Create a label…'}
      </MenuItem>
    </>
  );
}

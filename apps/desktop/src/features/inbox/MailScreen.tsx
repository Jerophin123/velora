import { useQuery } from '@tanstack/react-query';
import { MailOpen } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { EmptyState } from '@/components/feedback/EmptyState';
import { Splitter } from '@/components/layout/Splitter';
import { Kbd } from '@/components/ui/Kbd';
import { useCompose } from '@/features/compose/composeStore';
import type { OpenMenu } from '@/features/mail/ActionMenus';
import { useActions } from '@/features/mail/useActions';
import { useMessages } from '@/features/mail/useMessages';
import { viewRole } from '@/features/mail/views';
import { MessageReader } from '@/features/messages/MessageReader';
import { useSettings, useUpdateSettings } from '@/features/settings/useSettings';
import { byKey, keyLabel, useKeys } from '@/features/shortcuts/shortcuts';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { useShortcuts } from '@/hooks/useShortcuts';
import { mailboxesQuery } from '@/lib/api/mail';
import { MessageList } from './MessageList';

export function MailScreen() {
  const settings = useSettings();
  const updateSettings = useUpdateSettings();
  const keys = useKeys();
  const { view, messageId, selected, focusSearch, reading } = useNavigation();
  const { select, toggleSelected, openMessage, setReading } = useNavigation();
  const start = useCompose((state) => state.start);
  const list = useMessages();
  const { messages } = list;
  const actions = useActions();
  const { data: mailboxes = [] } = useQuery(mailboxesQuery);
  const wide = useMediaQuery('(min-width: 900px)');
  const split = wide && settings.readingPaneVisible;
  const below = settings.readingPane === 'bottom';
  const search = useRef<HTMLInputElement>(null);
  const [menu, setMenu] = useState<OpenMenu>(null);
  // Set only while dragging, so a change from elsewhere still applies.
  const [dragWidth, setDragWidth] = useState<number | null>(null);
  const listWidth = dragWidth ?? settings.messageListWidth;

  useEffect(() => {
    if (!focusSearch) return;
    search.current?.focus();
    useNavigation.setState({ focusSearch: false });
  }, [focusSearch]);

  const index = messages.findIndex((message) => message.id === messageId);
  const picked = messages.filter((message) => selected.has(message.id));
  // Keys act on the selection, or else on the open message.
  const targets = picked.length > 0 ? picked : messages.slice(index, index === -1 ? 0 : index + 1);
  const ids =
    targets.length > 0 ? targets.map((message) => message.id) : messageId ? [messageId] : [];
  const role = viewRole(view, mailboxes);

  const step = (offset: number) => {
    const target = messages[index === -1 ? 0 : index + offset];
    if (target) actions.open(target);
  };
  const onTargets = (action: (ids: string[]) => void) => () => {
    if (ids.length === 0) return false;
    action(ids);
  };
  const onOpen = (action: (id: string) => void) => () => {
    if (!messageId) return false;
    action(messageId);
  };

  useShortcuts({
    ...byKey(keys, {
      next: () => step(1),
      previous: () => step(-1),
      archive: onTargets((ids) => void actions.archive(ids)),
      trash: onTargets((ids) => {
        if (role !== 'trash') void actions.trash(ids);
      }),
      junk: onTargets((ids) => void actions.junk(ids)),
      star: onTargets((ids) => void actions.star(ids, !targets.every((row) => row.starred))),
      read: onTargets((ids) => void actions.read(ids, !targets.every((row) => row.read))),
      snooze: onTargets(() => setMenu('snooze')),
      move: onTargets(() => setMenu('move')),
      label: onTargets(() => setMenu('label')),
      followUp: onTargets(() => setMenu('followUp')),
      reply: onOpen((id) => void start('reply', id)),
      replyAll: onOpen((id) => void start('replyAll', id)),
      forward: onOpen((id) => void start('forward', id)),
      reading: onOpen(() => setReading(!reading)),
      select: onOpen(toggleSelected),
      selectAll: () => select(messages.map((message) => message.id)),
    }),
    // Without a key this answers to nothing.
    [keys.search]: () => search.current?.focus(),
    Escape: () => {
      if (reading) setReading(false);
      else if (picked.length > 0) select([]);
      else if (messageId) openMessage(null);
      else return false;
    },
  });

  const listPanel = (
    <MessageList
      list={list}
      picked={picked}
      actions={actions}
      role={role}
      searchRef={search}
      menu={picked.length > 0 ? menu : null}
      onMenu={setMenu}
    />
  );
  const reader = messageId && (
    <MessageReader
      key={messageId}
      id={messageId}
      actions={actions}
      role={role}
      position={{ index, total: messages.length, more: list.hasNextPage, step }}
      showBack={!split}
      menu={picked.length > 0 ? null : menu}
      onMenu={setMenu}
    />
  );

  if (reading && reader) return reader;
  if (!split) return reader || <div className="flex min-w-0 flex-1 flex-col">{listPanel}</div>;

  const empty = (
    <section aria-label="Message" className="flex min-w-0 flex-1">
      <EmptyState icon={MailOpen} title="No message open">
        Pick one from the list, or move through it with <Kbd>{keyLabel(keys.next) ?? '↓'}</Kbd> and{' '}
        <Kbd>{keyLabel(keys.previous) ?? '↑'}</Kbd>.
      </EmptyState>
    </section>
  );
  if (below) {
    return (
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex h-[45%] shrink-0 flex-col border-b border-line-strong">
          {listPanel}
        </div>
        <div className="flex min-h-0 flex-1">{reader || empty}</div>
      </div>
    );
  }
  return (
    <>
      <div className="flex max-w-[55%] shrink-0 flex-col" style={{ width: listWidth }}>
        {listPanel}
      </div>
      <Splitter
        width={listWidth}
        onResize={setDragWidth}
        onCommit={(messageListWidth) => {
          updateSettings({ messageListWidth });
          setDragWidth(null);
        }}
      />
      {reader || empty}
    </>
  );
}

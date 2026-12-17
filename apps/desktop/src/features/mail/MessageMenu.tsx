import {
  AlarmClock,
  Archive,
  Clock,
  FolderInput,
  Forward,
  Inbox,
  Mail,
  MailOpen,
  OctagonAlert,
  Reply,
  ReplyAll,
  Star,
  Tag,
  Trash2,
  UserRound,
} from 'lucide-react';
import { useState } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { Menu, MenuItem, MenuLine } from '@/components/ui/Menu';
import { useCompose } from '@/features/compose/composeStore';
import { keyLabel, useKeys, type ActionName } from '@/features/shortcuts/shortcuts';
import type { ComposeKind } from '@/types/generated/ComposeKind';
import type { MailboxRole } from '@/types/generated/MailboxRole';
import type { MessageSummary } from '@/types/generated/MessageSummary';
import {
  FollowUpChoices,
  LabelChoices,
  MailboxChoices,
  SnoozeChoices,
  sameAccount,
} from './ActionMenus';
import type { Actions } from './useActions';

interface MessageMenuProps {
  messages: MessageSummary[];
  actions: Actions;
  role: MailboxRole | null;
  at: DOMRect;
  /** Opens with these choices instead of the whole list. */
  first?: MenuPage | undefined;
  /** Opens the message, where that takes more than a click in the list. */
  onOpen?: () => void;
  onClose: () => void;
}

export type MenuPage = 'snooze' | 'followUp' | 'move' | 'label';

const PAGES = {
  snooze: SnoozeChoices,
  followUp: FollowUpChoices,
  move: MailboxChoices,
  label: LabelChoices,
};

/** What a right click on messages offers. Longer choices take the place of the first list. */
export function MessageMenu(props: MessageMenuProps) {
  const { messages, actions, role, at, onClose } = props;
  const keys = useKeys();
  const start = useCompose((state) => state.start);
  const openPerson = useNavigation((state) => state.openPerson);
  const [page, setPage] = useState<MenuPage | null>(props.first ?? null);
  const ids = messages.map((message) => message.id);
  const only = messages.length === 1 ? messages[0] : undefined;
  const unread = messages.some((message) => !message.read);
  const starred = messages.every((message) => message.starred);
  const key = (name: ActionName) => ({ detail: keyLabel(keys[name]) });
  const then = (run: () => void) => () => {
    onClose();
    run();
  };

  // An answer is written below its message, so that comes on screen first.
  const answer = (kind: ComposeKind, message: MessageSummary) =>
    then(() => {
      if (props.onOpen) props.onOpen();
      else actions.open(message);
      void start(kind, message.id);
    });

  if (page) {
    const Page = PAGES[page];
    return (
      <Menu key={page} label="Message actions" anchor={at} onClose={onClose}>
        <Page messages={messages} actions={actions} close={onClose} />
      </Menu>
    );
  }
  return (
    <Menu key="all" label="Message actions" anchor={at} onClose={onClose}>
      {only && (
        <>
          <MenuItem icon={Reply} {...key('reply')} onSelect={answer('reply', only)}>
            Reply
          </MenuItem>
          <MenuItem icon={ReplyAll} {...key('replyAll')} onSelect={answer('replyAll', only)}>
            Reply to all
          </MenuItem>
          <MenuItem icon={Forward} {...key('forward')} onSelect={answer('forward', only)}>
            Forward
          </MenuItem>
          <MenuLine />
        </>
      )}
      {role === 'trash' || role === 'junk' || role === 'archive' ? (
        <MenuItem icon={Inbox} onSelect={then(() => void actions.toInbox(ids))}>
          {role === 'junk' ? 'Not spam' : 'Move to inbox'}
        </MenuItem>
      ) : (
        <MenuItem
          icon={Archive}
          {...key('archive')}
          onSelect={then(() => void actions.archive(ids))}
        >
          Archive
        </MenuItem>
      )}
      {role !== 'trash' && (
        <MenuItem icon={Trash2} {...key('trash')} onSelect={then(() => void actions.trash(ids))}>
          Move to trash
        </MenuItem>
      )}
      {role !== 'junk' && (
        <MenuItem
          icon={OctagonAlert}
          {...key('junk')}
          onSelect={then(() => void actions.junk(ids))}
        >
          Mark as spam
        </MenuItem>
      )}
      <MenuLine />
      <MenuItem
        icon={unread ? MailOpen : Mail}
        {...key('read')}
        onSelect={then(() => void actions.read(ids, unread))}
      >
        {unread ? 'Mark read' : 'Mark unread'}
      </MenuItem>
      <MenuItem
        icon={Star}
        {...key('star')}
        onSelect={then(() => void actions.star(ids, !starred))}
      >
        {starred ? 'Remove star' : 'Star'}
      </MenuItem>
      <MenuLine />
      <MenuItem icon={Clock} {...key('snooze')} onSelect={() => setPage('snooze')}>
        Snooze…
      </MenuItem>
      <MenuItem icon={AlarmClock} {...key('followUp')} onSelect={() => setPage('followUp')}>
        Remind me…
      </MenuItem>
      <MenuItem
        icon={FolderInput}
        {...key('move')}
        disabled={!sameAccount(messages)}
        onSelect={() => setPage('move')}
      >
        Move to…
      </MenuItem>
      <MenuItem icon={Tag} {...key('label')} onSelect={() => setPage('label')}>
        Labels…
      </MenuItem>
      {only && !actions.isOwn(only) && (
        <>
          <MenuLine />
          <MenuItem icon={UserRound} onSelect={then(() => openPerson(only.from.email))}>
            About the sender
          </MenuItem>
        </>
      )}
    </Menu>
  );
}

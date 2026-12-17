import { useQueryClient } from '@tanstack/react-query';
import { useEffect, useEffectEvent } from 'react';
import { INBOX, useNavigation } from '@/app/router/navigation';
import { onArrival, cancelAutoReply } from '@/features/chat/autoReply';
import { useSettings } from '@/features/settings/useSettings';
import { useCompose } from '@/features/compose/composeStore';
import { AFFECTED, FOLLOW_UPS, accountsQuery, refresh } from '@/lib/api/mail';
import { subscribe } from '@/lib/tauri/bridge';
import { plural } from '@/lib/utilities/format';
import { useToasts } from '@/stores/toasts';
import type { CoreNews } from '@/types/generated/CoreNews';

/** Brings news from the Rust core to the screen. Only what changed is read again. */
export function useCoreEvents() {
  const client = useQueryClient();

  const { assistant } = useSettings();
  useEffect(() => {
    if (assistant === 'off') cancelAutoReply();
  }, [assistant]);

  const onNews = useEffectEvent((news: CoreNews) => {
    const { show } = useToasts.getState();
    const compose = useCompose.getState();
    const { openScreen, openView, openMessage } = useNavigation.getState();
    switch (news.type) {
      case 'newMail':
        void onArrival(client, news.messages);
        break;
      case 'mailChanged':
        void refresh(client, ...news.changes.flatMap((change) => AFFECTED[change]));
        break;
      case 'outboxChanged':
        void refresh(client, 'drafts', 'timeline');
        break;
      case 'followUpsChanged':
        void refresh(client, ...FOLLOW_UPS);
        break;
      case 'accountsChanged':
        void refresh(client, 'accounts', 'mailboxes', 'diagnostics');
        break;
      case 'accountStatus':
        client.setQueryData(accountsQuery.queryKey, (accounts) =>
          accounts?.map((info) =>
            info.account.id === news.accountId ? { ...info, status: news.status } : info,
          ),
        );
        void refresh(client, 'diagnostics', 'timeline');
        // The time of the last check is stored with the account.
        if (news.status.state === 'idle') void refresh(client, 'accounts');
        break;
      case 'messageSent':
        show(
          news.scheduled
            ? `“${news.subject || 'No subject'}” was sent as scheduled.`
            : 'Message sent.',
        );
        break;
      case 'sendFailed':
        show(`“${news.subject || 'No subject'}” was not sent. ${news.error}`, {
          tone: 'danger',
          action: { label: 'Open', run: () => openScreen('drafts') },
        });
        break;
      case 'reminder':
        show(`${plural(news.count, 'snoozed message')} returned to your inbox.`);
        break;
      case 'followUpsDue': {
        const id = news.replyTo;
        if (id) {
          show('Time to reply.', {
            action: {
              label: 'Reply',
              run: () => {
                openView(INBOX);
                openMessage(id);
                void compose.start('reply', id);
              },
            },
          });
          break;
        }
        show(`${plural(news.count, 'follow-up')} due.`, {
          action: { label: 'Show', run: () => openScreen('followUps') },
        });
        break;
      }
      case 'filesDropped':
        if (compose.activeId) compose.filesDropped();
        else show('Open a message you are writing to attach files to it.');
        break;
      case 'openDraft':
        void refresh(client, 'drafts');
        compose.openDraft(news.draftId);
        break;
      case 'openMessage':
        openView(INBOX);
        openMessage(news.messageId);
        break;
      case 'openInbox':
        openView(INBOX);
        break;
      case 'compose':
        void compose.start('new');
        break;
    }
  });

  useEffect(() => {
    const subscription = subscribe('core:event', ({ event }) => onNews(event));
    subscription.catch((error: unknown) => console.error('No core events', error));
    return () => void subscription.then((unlisten) => unlisten()).catch(() => undefined);
  }, []);
}

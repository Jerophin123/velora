import { CircleAlert, CloudOff, KeyRound } from 'lucide-react';
import { useNavigation } from '@/app/router/navigation';
import { Banner, TextButton } from '@/components/ui/Banner';
import { attempt } from '@/lib/api/attempt';
import { call } from '@/lib/tauri/bridge';
import type { AccountInfo } from '@/types/generated/AccountInfo';

/** Says which accounts cannot be reached and what to do about it. */
export function AccountNotices({ accounts }: { accounts: AccountInfo[] }) {
  const openSettings = useNavigation((state) => state.openSettings);
  const notices = accounts.filter(({ status }) =>
    ['needsAuth', 'offline', 'failed'].includes(status.state),
  );
  if (notices.length === 0) return null;
  return (
    <div className="flex flex-col gap-1.5 px-4 pb-3">
      {notices.map(({ account, status }) =>
        status.state === 'needsAuth' ? (
          <Banner
            key={account.id}
            icon={KeyRound}
            tone="danger"
            actions={<TextButton onClick={() => openSettings('accounts')}>Sign in</TextButton>}
          >
            <strong>{account.name}</strong> needs you to sign in again.
          </Banner>
        ) : (
          (status.state === 'offline' || status.state === 'failed') && (
            <Banner
              key={account.id}
              icon={status.state === 'failed' ? CircleAlert : CloudOff}
              actions={
                <TextButton onClick={() => void attempt(call('sync_now', { account: account.id }))}>
                  Try now
                </TextButton>
              }
            >
              <strong>{account.name}</strong>{' '}
              {status.state === 'failed'
                ? 'could not be synchronised.'
                : 'is offline. Changes are sent once it is back.'}
              <span className="block text-ink-faint">{status.message}</span>
            </Banner>
          )
        ),
      )}
    </div>
  );
}

import { useQuery } from '@tanstack/react-query';
import { CircleAlert, LoaderCircle, LockKeyhole, LockKeyholeOpen } from 'lucide-react';
import { Button } from '@/components/ui/Button';
import { ConnectionChecks } from '@/features/accounts/ConnectionChecks';
import { isEncrypted } from '@/features/accounts/providers';
import { StatusLine } from '@/features/accounts/StatusLine';
import { call } from '@/lib/tauri/bridge';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import { Frame } from './Frame';

interface VerifyStepProps {
  info: AccountInfo;
  onBack: () => void;
  onNext: () => void;
}

/** Signs in to both servers with what was stored, which is what every later start does too. */
export function VerifyStep({ info, onBack, onNext }: VerifyStepProps) {
  const { account } = info;
  const { data, error, isFetching, refetch } = useQuery({
    queryKey: ['setupCheck', account.id],
    queryFn: () => call('account_check', { id: account.id }),
    retry: false,
    gcTime: 0,
  });
  const safe = isEncrypted(account);
  const Lock = safe ? LockKeyhole : LockKeyholeOpen;
  return (
    <Frame
      step="verify"
      title={
        isFetching
          ? 'Checking the connection'
          : error
            ? 'The connection did not work'
            : 'You are connected'
      }
      intro={account.email}
      footer={
        <>
          <Button variant="ghost" className="-ml-3" onClick={onBack}>
            Back
          </Button>
          <span className="ml-auto" />
          {error && !isFetching && <Button onClick={() => void refetch()}>Try again</Button>}
          <Button variant="primary" autoFocus disabled={isFetching} onClick={onNext}>
            {error ? 'Continue anyway' : 'Continue'}
          </Button>
        </>
      }
    >
      {isFetching ? (
        <p role="status" className="flex items-center gap-2.5 text-ink-soft">
          <LoaderCircle
            size={17}
            strokeWidth={1.75}
            className="animate-spin text-accent"
            aria-hidden
          />
          Signing in to {account.incoming.host}
          {account.outgoing && ` and ${account.outgoing.host}`}
        </p>
      ) : error ? (
        <p role="alert" className="selectable flex gap-2.5 text-pretty">
          <CircleAlert
            size={17}
            strokeWidth={1.75}
            className="mt-px shrink-0 text-danger"
            aria-hidden
          />
          {error.message}
        </p>
      ) : (
        data && <ConnectionChecks config={account} result={data} />
      )}
      <div className="mt-5 flex flex-col gap-2 text-small text-ink-soft">
        <p className="flex items-start gap-1.5">
          <Lock
            size={14}
            strokeWidth={1.75}
            aria-hidden
            className={`mt-0.5 shrink-0 ${safe ? 'text-accent' : 'text-danger'}`}
          />
          {safe
            ? 'Encrypted, with a verified certificate.'
            : 'Not fully encrypted. Others on the network could read your password and mail.'}
        </p>
        <div role="status">
          <StatusLine info={info} />
        </div>
      </div>
    </Frame>
  );
}

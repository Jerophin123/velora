import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Glyph } from '@/components/ui/Glyph';
import { useState } from 'react';
import { ErrorState } from '@/components/feedback/ErrorState';
import { TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Confirm } from '@/components/ui/Confirm';
import { Dialog } from '@/components/ui/Dialog';
import { attempt, messageOf } from '@/lib/api/attempt';
import { accountsQuery, MAIL, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { plural } from '@/lib/utilities/format';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import type { Identity } from '@/types/generated/Identity';
import { ConnectAccount } from './ConnectAccount';
import { EditAccountDialog } from './EditAccountDialog';
import { IdentityForm } from './IdentityForm';
import { ProviderTile } from './ProviderLogo';
import { isEncrypted, PROTOCOLS } from './providers';
import { StatusLine } from './StatusLine';

export function AccountsSection() {
  const { data: accounts, error, refetch } = useQuery(accountsQuery);
  const [adding, setAdding] = useState(false);
  const [added, setAdded] = useState<Identity | null>(null);
  if (error) {
    return (
      <ErrorState
        title="Accounts could not be read"
        message={error.message}
        onRetry={() => void refetch()}
      />
    );
  }
  const close = () => {
    setAdding(false);
    setAdded(null);
  };
  return (
    <>
      {accounts?.length === 0 && (
        <p className="mb-5 text-pretty text-ink-soft">
          No accounts connected. VELORA talks directly to your mail provider. Your mail is stored on
          this computer and passes through no other service.
        </p>
      )}
      <ul className="mb-5 flex flex-col gap-4">
        {accounts?.map((info, index) => (
          <AccountCard key={info.account.id} info={info} isDefault={index === 0} />
        ))}
      </ul>
      <Button variant="primary" onClick={() => setAdding(true)}>
        <Glyph name="plus" />
        Add account
      </Button>
      {(adding || added) && (
        <Dialog title={added ? 'Your name and signature' : 'Add an account'} wide onClose={close}>
          {added ? (
            <IdentityForm
              identity={added}
              action="Done"
              canChoose={false}
              onSaved={close}
              onCancel={close}
            />
          ) : (
            <ConnectAccount onAdded={(info) => setAdded(info.identities[0] ?? null)} />
          )}
        </Dialog>
      )}
    </>
  );
}

type Asking = 'edit' | 'signIn' | 'remove' | Identity | null;

function AccountCard({ info, isDefault }: { info: AccountInfo; isDefault: boolean }) {
  const client = useQueryClient();
  const { account, identities, status } = info;
  const [asking, setAsking] = useState<Asking>(null);
  const [test, setTest] = useState<{ ok: boolean; text: string } | 'running' | null>(null);
  const protocol = PROTOCOLS.find(({ value }) => value === account.protocol)?.label;

  const check = async () => {
    setTest('running');
    try {
      const result = await call('account_check', { id: account.id });
      const parts = [
        `${account.incoming.host} answered in ${result.incomingMs} ms`,
        result.mailboxes !== null && plural(result.mailboxes, 'mailbox', 'mailboxes'),
        account.outgoing &&
          result.outgoingMs !== null &&
          `${account.outgoing.host} in ${result.outgoingMs} ms`,
      ];
      setTest({ ok: true, text: `${parts.filter(Boolean).join(', ')}.` });
    } catch (error) {
      setTest({ ok: false, text: messageOf(error) });
    }
  };
  const newIdentity: Identity = {
    id: crypto.randomUUID(),
    accountId: account.id,
    name: identities[0]?.name ?? '',
    email: '',
    signature: '',
    isDefault: false,
  };
  const close = () => setAsking(null);

  return (
    <li
      className="rounded-panel border border-line-strong p-4 shadow-panel"
      aria-label={account.name}
    >
      <div className="flex flex-wrap items-start gap-3.5">
        <ProviderTile provider={account.provider} />
        <div className="min-w-0 flex-1">
          <h3 className="flex min-w-0 items-center gap-2 font-semibold">
            <span className="truncate">{account.name}</span>
            {isDefault && (
              <span className="shrink-0 rounded-full bg-accent-soft px-2 text-micro leading-5 font-medium text-accent">
                Default
              </span>
            )}
          </h3>
          <p className="truncate text-small text-ink-faint">
            {account.name !== account.email && `${account.email} · `}
            {protocol} · {account.incoming.host}
            {!isEncrypted(account) && <span className="text-danger"> · Not encrypted</span>}
          </p>
          <div role="status" className="mt-1.5">
            <StatusLine info={info} />
          </div>
        </div>
        {status.state === 'needsAuth' && (
          <Button variant="primary" onClick={() => setAsking('signIn')}>
            <Glyph name="key" />
            Sign in
          </Button>
        )}
      </div>

      <h4 className="mt-4 mb-1 text-micro font-medium tracking-[0.08em] text-ink-faint uppercase">
        Identities
      </h4>
      <ul className="divide-y divide-line rounded-box border border-line px-3">
        {identities.map((identity) => (
          <li key={identity.id} className="flex items-center gap-3 py-1.5">
            <span className="min-w-0 flex-1 truncate">
              {identity.name ? `${identity.name} <${identity.email}>` : identity.email}
              {identity.isDefault && identities.length > 1 && (
                <span className="ml-2 text-small text-accent">Default</span>
              )}
            </span>
            <TextButton onClick={() => setAsking(identity)}>Edit</TextButton>
            {identities.length > 1 && (
              <TextButton
                onClick={() =>
                  void attempt(call('identity_delete', { id: identity.id })).then(() =>
                    refresh(client, 'accounts'),
                  )
                }
              >
                Remove
              </TextButton>
            )}
          </li>
        ))}
      </ul>

      {test && test !== 'running' && (
        <p
          role={test.ok ? 'status' : 'alert'}
          className={`selectable mt-2 text-small text-pretty ${test.ok ? 'text-accent' : 'text-danger'}`}
        >
          {test.text}
        </p>
      )}
      <div className="mt-4 flex flex-wrap gap-2">
        <Button onClick={() => setAsking('edit')}>
          <Glyph name="pencil" />
          Edit
        </Button>
        <Button disabled={test === 'running'} onClick={() => void check()}>
          <Glyph name="pulse" busy={test === 'running'} />
          {test === 'running' ? 'Testing…' : 'Test connection'}
        </Button>
        <Button onClick={() => setAsking(newIdentity)}>
          <Glyph name="userPlus" />
          Add identity
        </Button>
        {!isDefault && (
          <Button
            onClick={() =>
              void attempt(call('account_make_default', { id: account.id })).then(() =>
                refresh(client, 'accounts'),
              )
            }
          >
            <Glyph name="star" />
            Make default
          </Button>
        )}
        <Button variant="danger" className="ml-auto" onClick={() => setAsking('remove')}>
          <Glyph name="trash" />
          Remove…
        </Button>
      </div>

      {(asking === 'edit' || asking === 'signIn') && (
        <EditAccountDialog account={account} signInOnly={asking === 'signIn'} onClose={close} />
      )}
      {asking !== null && typeof asking === 'object' && (
        <Dialog title="Identity" wide onClose={close}>
          <IdentityForm
            identity={asking}
            action="Save"
            canChoose={!asking.isDefault}
            onSaved={close}
            onCancel={close}
          />
        </Dialog>
      )}
      {asking === 'remove' && (
        <Confirm
          title={`Remove ${account.name}?`}
          action="Remove account"
          hold
          onClose={close}
          onConfirm={async () => {
            await attempt(call('account_remove', { id: account.id }));
            await refresh(client, 'accounts', 'drafts', ...MAIL);
          }}
        >
          Its messages, drafts and password are deleted from this computer. Nothing changes on the
          server.
        </Confirm>
      )}
    </li>
  );
}

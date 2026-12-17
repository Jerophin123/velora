import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import { ProgressButton } from '@/components/ui/ProgressButton';
import { Select, TextField } from '@/components/ui/TextField';
import { messageOf } from '@/lib/api/attempt';
import { MAIL, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { useToasts } from '@/stores/toasts';
import type { Account } from '@/types/generated/Account';
import type { AccountConfig } from '@/types/generated/AccountConfig';
import type { SignInProof } from '@/types/generated/SignInProof';
import { ServerFields } from './ServerFields';
import { BrowserSignInButton, PasswordField } from './SignInFields';

const DAYS = [
  { value: '30', label: 'The last month' },
  { value: '90', label: 'The last 3 months' },
  { value: '365', label: 'The last year' },
  { value: '1825', label: 'The last 5 years' },
  { value: '36500', label: 'Everything' },
];
const DELETE_AFTER = [
  { value: 'never', label: 'Never' },
  { value: '0', label: 'At once' },
  { value: '7', label: 'After a week' },
  { value: '30', label: 'After a month' },
];
/** Keeps a value that was chosen elsewhere selectable. */
const withValue = (options: { value: string; label: string }[], value: string) =>
  options.some((option) => option.value === value)
    ? options
    : [...options, { value, label: `${value} days` }];

const configOf = (account: Account): AccountConfig => ({
  name: account.name,
  email: account.email,
  provider: account.provider,
  protocol: account.protocol,
  auth: account.auth,
  username: account.username,
  incoming: account.incoming,
  outgoing: account.outgoing,
  outgoingSignIn: account.outgoingSignIn,
  outgoingUsername: account.outgoingUsername,
  syncDays: account.syncDays,
  deleteAfterDays: account.deleteAfterDays,
});

/** Changes an account, or only signs in again. New servers and secrets are tried before saving. */
export function EditAccountDialog(props: {
  account: Account;
  signInOnly: boolean;
  onClose: () => void;
}) {
  const { account, signInOnly, onClose } = props;
  const client = useQueryClient();
  const [config, setConfig] = useState<AccountConfig>(() => configOf(account));
  const [password, setPassword] = useState('');
  const [outgoingPassword, setOutgoingPassword] = useState('');
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const { data: suggestion } = useQuery({
    queryKey: ['sign-in-methods', account.id],
    queryFn: () =>
      call('account_suggest', {
        email: account.email,
        provider: account.provider,
        protocol: account.protocol,
      }),
    enabled: account.provider !== 'custom',
  });

  const save = async (proof: SignInProof | null) => {
    setBusy(true);
    setProblem(null);
    try {
      await call('account_update', {
        id: account.id,
        config,
        proof,
        outgoingPassword: outgoingPassword || null,
      });
      await refresh(client, 'accounts', ...MAIL);
      useToasts.getState().show('Account saved.');
      onClose();
    } catch (error) {
      setProblem(messageOf(error));
      setBusy(false);
    }
  };

  return (
    <Dialog
      title={signInOnly ? `Sign in to ${account.name}` : 'Edit account'}
      wide
      onClose={onClose}
    >
      <form
        className="flex flex-col gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          void save(password ? { type: 'password', password } : null);
        }}
      >
        {!signInOnly && (
          <>
            <TextField
              label="Account name"
              hint="Only you see this."
              value={config.name}
              onChange={(event) => setConfig({ ...config, name: event.target.value })}
            />
            <div className="grid grid-cols-2 gap-3">
              <Select
                label="Keep messages readable offline"
                value={String(config.syncDays)}
                options={withValue(DAYS, String(config.syncDays))}
                onChange={(days) => setConfig({ ...config, syncDays: Number(days) })}
              />
              {config.protocol === 'pop3' && (
                <Select
                  label="Delete from the server"
                  value={String(config.deleteAfterDays ?? 'never')}
                  options={withValue(DELETE_AFTER, String(config.deleteAfterDays ?? 'never'))}
                  onChange={(days) =>
                    setConfig({
                      ...config,
                      deleteAfterDays: days === 'never' ? null : Number(days),
                    })
                  }
                />
              )}
            </div>
            <ServerFields
              config={config}
              onChange={setConfig}
              outgoingPassword={outgoingPassword}
              onOutgoingPassword={setOutgoingPassword}
              stored={account.outgoingSignIn === 'own'}
            />
          </>
        )}
        {config.auth === 'password' ? (
          <PasswordField
            label={signInOnly ? undefined : 'New password'}
            autoFocus={signInOnly}
            value={password}
            appPasswordUrl={suggestion?.appPasswordUrl ?? null}
            onChange={setPassword}
          />
        ) : (
          <BrowserSignInButton
            provider={config.provider}
            email={config.email}
            disabled={busy}
            onSignedIn={(proof) => void save(proof)}
          />
        )}
        {problem && (
          <p role="alert" className="selectable border-l-4 border-danger pl-3 text-pretty">
            {problem}
          </p>
        )}
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          {(!signInOnly || config.auth === 'password') && (
            <ProgressButton
              type="submit"
              busy={busy}
              disabled={!config.name.trim() || (signInOnly && !password)}
            >
              Save
            </ProgressButton>
          )}
        </div>
      </form>
    </Dialog>
  );
}

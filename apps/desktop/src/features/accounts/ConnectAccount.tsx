import { useQueryClient } from '@tanstack/react-query';
import { useState, type ReactNode } from 'react';
import { Glyph } from '@/components/ui/Glyph';
import { Button } from '@/components/ui/Button';
import { ProgressButton } from '@/components/ui/ProgressButton';
import { Segmented } from '@/components/ui/Segmented';
import { TextField } from '@/components/ui/TextField';
import { messageOf } from '@/lib/api/attempt';
import { MAIL, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import type { AccountConfig } from '@/types/generated/AccountConfig';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import type { AccountSuggestion } from '@/types/generated/AccountSuggestion';
import type { ConnectionResult } from '@/types/generated/ConnectionResult';
import type { Protocol } from '@/types/generated/Protocol';
import type { Provider } from '@/types/generated/Provider';
import type { SignInProof } from '@/types/generated/SignInProof';
import { ConnectionChecks } from './ConnectionChecks';
import { ProviderCards } from './ProviderCards';
import { isEncrypted, noSignInReason, protocolsOf, providerName } from './providers';
import { ServerFields } from './ServerFields';
import { BrowserSignInButton, PasswordField } from './SignInFields';

type Step =
  | { name: 'provider' }
  | { name: 'address'; provider: Provider }
  | { name: 'signIn'; suggestion: AccountSuggestion }
  | {
      name: 'verified';
      suggestion: AccountSuggestion;
      secrets: Secrets;
      result: ConnectionResult;
    };

interface Secrets {
  proof: SignInProof;
  /** Only when the outgoing server has its own sign-in. */
  outgoingPassword: string | null;
}

interface ConnectAccountProps {
  onAdded: (info: AccountInfo) => void;
  /** Adds the account as soon as the test passes. For a place that shows the result itself. */
  direct?: boolean;
  /** Shown below the list of providers. */
  footer?: ReactNode;
}

/** Connects an account: provider, address, sign-in, and a real test of the connection. */
export function ConnectAccount({ onAdded, direct = false, footer }: ConnectAccountProps) {
  const client = useQueryClient();
  const [step, setStep] = useState<Step>({ name: 'provider' });
  const [email, setEmail] = useState('');
  const add = async (config: AccountConfig, secrets: Secrets) => {
    const info = await call('account_add', { config, ...secrets, displayName: '' });
    await refresh(client, 'accounts', ...MAIL);
    onAdded(info);
  };

  switch (step.name) {
    case 'provider':
      return (
        <>
          <ProviderCards onChoose={(provider) => setStep({ name: 'address', provider })} />
          {footer}
        </>
      );
    case 'address':
      return (
        <AddressStep
          provider={step.provider}
          email={email}
          onEmail={setEmail}
          onBack={() => setStep({ name: 'provider' })}
          onFound={(suggestion) => setStep({ name: 'signIn', suggestion })}
        />
      );
    case 'signIn':
      return (
        <SignInStep
          suggestion={step.suggestion}
          onBack={() => setStep({ name: 'address', provider: step.suggestion.config.provider })}
          onVerified={async (suggestion, secrets, result) => {
            if (direct) await add(suggestion.config, secrets);
            else setStep({ name: 'verified', suggestion, secrets, result });
          }}
        />
      );
    case 'verified':
      return (
        <VerifiedStep
          config={step.suggestion.config}
          result={step.result}
          onBack={() => setStep({ name: 'signIn', suggestion: step.suggestion })}
          onAdd={() => add(step.suggestion.config, step.secrets)}
        />
      );
  }
}

function Problem({ children }: { children: ReactNode }) {
  return (
    <p role="alert" className="selectable border-l-4 border-danger pl-3 text-pretty">
      {children}
    </p>
  );
}

function Buttons({ onBack, children }: { onBack: () => void; children?: ReactNode }) {
  return (
    <div data-buttons className="mt-1 flex items-center justify-between gap-2">
      <Button variant="ghost" onClick={onBack} className="-ml-3">
        <Glyph name="back" />
        Back
      </Button>
      {children}
    </div>
  );
}

interface AddressStepProps {
  provider: Provider;
  email: string;
  onEmail: (email: string) => void;
  onBack: () => void;
  onFound: (suggestion: AccountSuggestion) => void;
}

function AddressStep({ provider, email, onEmail, onBack, onFound }: AddressStepProps) {
  const [protocol, setProtocol] = useState<Protocol>('imap');
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const protocols = protocolsOf(provider);

  const look = async () => {
    setBusy(true);
    setProblem(null);
    try {
      onFound(await call('account_suggest', { email: email.trim(), provider, protocol }));
    } catch (error) {
      setProblem(messageOf(error));
      setBusy(false);
    }
  };
  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        void look();
      }}
    >
      <TextField
        label="Email address"
        type="email"
        autoFocus
        value={email}
        placeholder="you@example.org"
        onChange={(event) => onEmail(event.target.value)}
      />
      {protocols.length > 0 && (
        <div>
          <Segmented label="Protocol" value={protocol} options={protocols} onChange={setProtocol} />
          {protocol === 'pop3' && (
            <p className="mt-2 text-small text-pretty text-ink-faint">
              POP3 only downloads the inbox. Folders, stars and read marks stay on this computer.
            </p>
          )}
        </div>
      )}
      {problem && <Problem>{problem}</Problem>}
      <Buttons onBack={onBack}>
        <ProgressButton type="submit" icon="forward" busy={busy} disabled={!email.includes('@')}>
          Continue
        </ProgressButton>
      </Buttons>
    </form>
  );
}

interface SignInStepProps {
  suggestion: AccountSuggestion;
  onBack: () => void;
  onVerified: (
    suggestion: AccountSuggestion,
    secrets: Secrets,
    result: ConnectionResult,
  ) => Promise<void>;
}

function SignInStep({ suggestion, onBack, onVerified }: SignInStepProps) {
  const { signIn, appPasswordUrl, found } = suggestion;
  const [config, setConfig] = useState(suggestion.config);
  const [password, setPassword] = useState('');
  const [outgoingPassword, setOutgoingPassword] = useState('');
  const [checking, setChecking] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const impossible = noSignInReason(config.provider, signIn);
  const browser = config.auth === 'oauth';

  const check = async (proof: SignInProof) => {
    setChecking(true);
    setProblem(null);
    try {
      const own = config.outgoingSignIn === 'own';
      const secrets = { proof, outgoingPassword: own ? outgoingPassword : null };
      const result = await call('account_check_new', { config, ...secrets });
      await onVerified({ ...suggestion, config }, secrets, result);
    } catch (error) {
      setProblem(messageOf(error));
      setChecking(false);
    }
  };

  if (impossible) {
    return (
      <div className="flex flex-col gap-4">
        <Problem>{impossible}</Problem>
        <Buttons onBack={onBack} />
      </div>
    );
  }
  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        if (!browser) void check({ type: 'password', password });
      }}
    >
      <p className="text-pretty text-ink-soft">
        {found
          ? config.email
          : `VELORA did not find the settings for ${config.email}. Please check them below.`}
      </p>
      {browser ? (
        <BrowserSignInButton
          provider={config.provider}
          email={config.email}
          disabled={checking}
          onSignedIn={(proof) => void check(proof)}
        />
      ) : (
        <PasswordField
          autoFocus
          value={password}
          appPasswordUrl={appPasswordUrl}
          onChange={setPassword}
        />
      )}
      {signIn.length > 1 && (
        <button
          type="button"
          onClick={() => setConfig({ ...config, auth: browser ? 'password' : 'oauth' })}
          className="self-start font-semibold text-accent hover:underline"
        >
          {browser ? 'Use an app password instead' : 'Sign in with the browser instead'}
        </button>
      )}
      <details open={!found}>
        <summary className="mb-3 w-fit rounded-control text-ink-soft">Server settings</summary>
        <ServerFields
          config={config}
          onChange={setConfig}
          outgoingPassword={outgoingPassword}
          onOutgoingPassword={setOutgoingPassword}
        />
      </details>
      {problem && <Problem>{problem}</Problem>}
      {checking && (
        <p role="status" className="text-ink-soft">
          Signing in to {config.incoming.host}
        </p>
      )}
      <Buttons onBack={onBack}>
        {!browser && (
          <ProgressButton type="submit" icon="key" busy={checking} disabled={!password}>
            {isEncrypted(config) ? 'Connect' : 'Connect without encryption'}
          </ProgressButton>
        )}
      </Buttons>
    </form>
  );
}

interface VerifiedStepProps {
  config: AccountConfig;
  result: ConnectionResult;
  onBack: () => void;
  onAdd: () => Promise<void>;
}

function VerifiedStep({ config, result, onBack, onAdd }: VerifiedStepProps) {
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  return (
    <div className="flex flex-col gap-4">
      <p className="text-ink-soft">
        {providerName(config.provider) === 'Other' ? 'Your server' : providerName(config.provider)}{' '}
        accepted the sign-in{' '}
        {isEncrypted(config)
          ? 'over a verified, encrypted connection.'
          : 'over a connection that is not fully encrypted. Others on the network could read your password and mail.'}
      </p>
      <ConnectionChecks config={config} result={result} />
      {problem && <Problem>{problem}</Problem>}
      <Buttons onBack={onBack}>
        <Button
          variant="primary"
          autoFocus
          disabled={busy}
          onClick={() => {
            setBusy(true);
            setProblem(null);
            onAdd().catch((error: unknown) => {
              setProblem(messageOf(error));
              setBusy(false);
            });
          }}
        >
          <Glyph name="plus" busy={busy} />
          {busy ? 'Adding…' : 'Add this account'}
        </Button>
      </Buttons>
    </div>
  );
}

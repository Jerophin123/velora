import { ExternalLink } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { TextField } from '@/components/ui/TextField';
import { attempt, messageOf } from '@/lib/api/attempt';
import { call } from '@/lib/tauri/bridge';
import type { Provider } from '@/types/generated/Provider';
import type { SignInProof } from '@/types/generated/SignInProof';
import { providerName } from './providers';

interface PasswordFieldProps {
  value: string;
  appPasswordUrl: string | null;
  label?: string;
  autoFocus?: boolean;
  onChange: (value: string) => void;
}

export function PasswordField({ appPasswordUrl, label, onChange, ...props }: PasswordFieldProps) {
  return (
    <TextField
      {...props}
      type="password"
      label={label ?? (appPasswordUrl ? 'App password' : 'Password')}
      hint={
        appPasswordUrl ? (
          <>
            Your normal password does not work here.{' '}
            <TextButton onClick={() => void attempt(call('link_open', { url: appPasswordUrl }))}>
              Create an app password
            </TextButton>
          </>
        ) : (
          'Kept in your system’s credential store, never in VELORA’s database.'
        )
      }
      onChange={(event) => onChange(event.target.value)}
    />
  );
}

interface BrowserSignInProps {
  provider: Provider;
  email: string;
  disabled?: boolean;
  onSignedIn: (proof: SignInProof) => void;
}

/** Signs in on the provider's own page, in the person's web browser. */
export function BrowserSignInButton({ provider, email, disabled, onSignedIn }: BrowserSignInProps) {
  const [waiting, setWaiting] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const active = useRef(false);
  useEffect(
    () => () => {
      if (active.current) void call('sign_in_cancel').catch(() => undefined);
    },
    [],
  );

  const start = async () => {
    setWaiting(true);
    setProblem(null);
    active.current = true;
    try {
      const signInId = await call('sign_in_start', { provider, email });
      await call('sign_in_finish', { signInId });
      active.current = false;
      setWaiting(false);
      onSignedIn({ type: 'browser', signInId });
    } catch (error) {
      if (active.current) setProblem(messageOf(error));
      active.current = false;
      setWaiting(false);
    }
  };

  return (
    <div>
      {waiting ? (
        <div role="status" className="flex items-center gap-3 rounded-control bg-hover p-3">
          <p className="flex-1 text-pretty">
            Finish signing in to {providerName(provider)} in your web browser.
          </p>
          <Button
            onClick={() => {
              active.current = false;
              void attempt(call('sign_in_cancel'));
            }}
          >
            Cancel
          </Button>
        </div>
      ) : (
        <Button variant="primary" disabled={disabled} onClick={() => void start()}>
          <ExternalLink size={16} strokeWidth={1.75} aria-hidden />
          Sign in with {providerName(provider)}
        </Button>
      )}
      {problem && (
        <p role="alert" className="mt-2 text-danger">
          {problem}
        </p>
      )}
    </div>
  );
}

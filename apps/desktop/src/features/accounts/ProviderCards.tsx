import { useQueries } from '@tanstack/react-query';
import { AtSign, ChevronRight, ShieldCheck } from 'lucide-react';
import { call } from '@/lib/tauri/bridge';
import type { AuthMethod } from '@/types/generated/AuthMethod';
import type { Provider } from '@/types/generated/Provider';
import { PROVIDERS } from './providers';

const signInText = (methods: AuthMethod[]) =>
  methods.length === 0
    ? 'Not available in this build'
    : methods.length === 2
      ? 'Sign in with your browser or an app password'
      : methods[0] === 'oauth'
        ? 'Sign in with your browser'
        : 'Sign in with an app password';

/** The providers, each with the ways to sign in that really work in this build. */
export function ProviderCards({ onChoose }: { onChoose: (provider: Provider) => void }) {
  // For a known provider this reads a built-in table. Nothing is sent, so any address will do.
  const answers = useQueries({
    queries: PROVIDERS.map(({ value }) => ({
      queryKey: ['signInMethods', value],
      queryFn: () =>
        call('account_suggest', {
          email: 'someone@example.org',
          provider: value,
          protocol: 'imap' as const,
        }),
      enabled: value !== 'custom',
      retry: false,
    })),
  });
  return (
    <>
      <ul className="flex flex-col gap-2">
        {PROVIDERS.map(({ value, label, hint }, index) => {
          const methods = answers[index]?.data?.signIn;
          const text =
            value === 'custom' ? 'Sign in with your password' : methods && signInText(methods);
          return (
            <li key={value}>
              <button
                type="button"
                onClick={() => onChoose(value)}
                className="flex w-full items-center gap-3.5 rounded-control border border-line-strong bg-sheet px-3.5 py-3 text-left transition duration-150 hover:border-ink-faint hover:bg-raised"
              >
                <span
                  aria-hidden
                  className="grid size-9 shrink-0 place-items-center rounded-control bg-accent-soft text-read font-semibold text-accent"
                >
                  {value === 'custom' ? <AtSign size={17} strokeWidth={1.75} /> : label.charAt(0)}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="flex items-baseline gap-2">
                    <span className="font-semibold">{label}</span>
                    <span className="truncate text-ink-soft">{hint}</span>
                  </span>
                  <span className="block min-h-[18px] text-small text-ink-faint">{text}</span>
                </span>
                <ChevronRight size={16} className="text-ink-faint" aria-hidden />
              </button>
            </li>
          );
        })}
      </ul>
      <p className="mt-4 flex gap-2 text-small text-pretty text-ink-soft">
        <ShieldCheck
          size={15}
          strokeWidth={1.75}
          className="mt-px shrink-0 text-accent"
          aria-hidden
        />
        VELORA talks to your provider directly. Passwords and sign-ins are kept in your system’s
        credential store.
      </p>
    </>
  );
}

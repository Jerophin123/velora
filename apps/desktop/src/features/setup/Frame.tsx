import { clsx } from 'clsx';
import { Check } from 'lucide-react';
import type { ReactNode } from 'react';
import { Logo } from '@/components/layout/Logo';
import type { SetupStep } from '@/types/generated/SetupStep';

const STEPS: readonly { step: SetupStep; title: string }[] = [
  { step: 'welcome', title: 'Welcome' },
  { step: 'account', title: 'Connect an account' },
  { step: 'verify', title: 'Check the connection' },
  { step: 'identity', title: 'Your name' },
  { step: 'appearance', title: 'Appearance' },
  { step: 'workspace', title: 'Your workspace' },
  { step: 'complete', title: 'Ready' },
];

export function Brand() {
  return (
    <span className="flex items-center gap-2.5">
      <Logo />
      <span className="font-semibold tracking-[0.14em]">VELORA</span>
    </span>
  );
}

interface FrameProps {
  step: SetupStep;
  title: string;
  intro?: ReactNode;
  children: ReactNode;
  /** Buttons that lead to other steps. */
  footer?: ReactNode;
}

/** Where the person is, on graphite, beside the step itself on ivory. */
export function Frame({ step, title, intro, children, footer }: FrameProps) {
  const at = STEPS.findIndex((entry) => entry.step === step);
  return (
    <main className="flex h-full bg-ivory">
      <aside className="on-dark flex w-[272px] shrink-0 flex-col bg-sheet px-7 py-9 text-ink max-[860px]:hidden">
        <Brand />
        <ol aria-label="Setup" className="mt-14 flex flex-col gap-4">
          {STEPS.map((entry, index) => (
            <li
              key={entry.step}
              aria-current={index === at ? 'step' : undefined}
              className={clsx(
                'flex items-center gap-3',
                index === at ? 'font-medium' : index < at ? 'text-ink-soft' : 'text-ink-faint',
              )}
            >
              <span
                className={clsx(
                  'grid size-5 shrink-0 place-items-center rounded-full border',
                  index === at
                    ? 'border-accent'
                    : index < at
                      ? 'border-accent-soft bg-accent-soft text-accent'
                      : 'border-line-strong',
                )}
              >
                {index < at && <Check size={12} strokeWidth={2.5} aria-label="Done" />}
                {index === at && <span className="size-2 rounded-full bg-accent" />}
              </span>
              {entry.title}
            </li>
          ))}
        </ol>
        <p className="mt-auto text-small text-pretty text-ink-faint">
          You can close VELORA at any point. Setup continues where you left it.
        </p>
      </aside>
      <div className="min-w-0 flex-1 overflow-y-auto">
        <div className="mx-auto flex min-h-full w-full max-w-[640px] flex-col justify-center px-8 py-12">
          <p className="mb-8 flex items-center justify-between min-[861px]:hidden">
            <Brand />
            <span className="text-small text-ink-faint">
              Step {at + 1} of {STEPS.length}
            </span>
          </p>
          <div key={step} className="setup-step">
            <h1 className="text-headline font-semibold text-balance">{title}</h1>
            {intro && (
              <p className="mt-2.5 max-w-[54ch] text-read text-pretty text-ink-soft">{intro}</p>
            )}
            <div className="mt-8">{children}</div>
            {footer && <div className="mt-9 flex flex-wrap items-center gap-2">{footer}</div>}
          </div>
        </div>
      </div>
    </main>
  );
}

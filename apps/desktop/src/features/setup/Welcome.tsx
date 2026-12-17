import { Button } from '@/components/ui/Button';
import { LegalLinks } from '@/features/legal/LegalText';
import { AppPreview } from './AppPreview';
import { Brand } from './Frame';

interface WelcomeProps {
  onStart: () => void;
  onExplore: () => void;
}

export function Welcome({ onStart, onExplore }: WelcomeProps) {
  return (
    <main className="flex h-full bg-ivory">
      <section className="on-dark flex w-[46%] min-w-[400px] shrink-0 flex-col overflow-y-auto bg-sheet px-[clamp(32px,5vw,72px)] py-10 text-ink max-[860px]:w-full">
        <Brand />
        <div className="setup-step my-auto py-12">
          <h1 className="text-display font-semibold">
            Email,
            <br />
            Reimagined.
          </h1>
          <p className="mt-6 max-w-[42ch] text-read text-pretty text-ink-soft">
            See what needs an answer, what you are waiting for and what can wait. All your accounts
            in one place, with your mail stored on this computer.
          </p>
          <div className="mt-9 flex flex-wrap items-center gap-2">
            <Button variant="primary" autoFocus className="h-10! px-5!" onClick={onStart}>
              Connect your email
            </Button>
            <Button variant="ghost" className="h-10!" onClick={onExplore}>
              Look around first
            </Button>
          </div>
        </div>
        <p className="max-w-[48ch] text-small text-pretty text-ink-faint">
          No VELORA servers and no tracking. Remote images stay blocked until you ask for them.
        </p>
        <div className="mt-3">
          <LegalLinks />
        </div>
      </section>
      <div className="flex min-w-0 flex-1 items-center overflow-hidden pl-[clamp(24px,4vw,64px)] max-[860px]:hidden">
        <AppPreview className="w-[720px] shrink-0" />
      </div>
    </main>
  );
}

import { LockKeyhole } from 'lucide-react';
import { Glyph } from '@/components/ui/Glyph';
import { Button } from '@/components/ui/Button';
import { Logo } from '@/components/layout/Logo';
import { LegalLinks } from '@/features/legal/LegalText';
import { AppPreview } from './AppPreview';
import { Backdrop, order, TopBar } from './Frame';

interface WelcomeProps {
  onStart: () => void;
  onExplore: () => void;
}

/** The first thing anyone sees: one sentence, one action, and the application rising below. */
export function Welcome({ onStart, onExplore }: WelcomeProps) {
  return (
    <main className="setup-canvas relative isolate flex h-full flex-col overflow-hidden bg-ivory">
      <Backdrop />
      <TopBar landing={false} end={<LegalLinks />} />
      <div className="flex min-h-0 flex-1 flex-col items-center overflow-y-auto px-8 text-center">
        <div className="flex flex-col items-center pt-[clamp(20px,6vh,72px)]">
          {/* The start screen's mark flies into this one. */}
          <span className="flex" data-splash-target>
            <Logo size={56} draw />
          </span>
          <h1 className="mt-7 text-display font-semibold">
            <span className="line-reveal">
              <span style={order(0)}>Email,</span>
            </span>
            <span className="line-reveal">
              <span className="sweep">Reimagined.</span>
            </span>
          </h1>
          <p
            className="rise mt-6 max-w-[48ch] text-read text-pretty text-ink-soft"
            style={order(0, 450)}
          >
            See what needs an answer, what you are waiting for and what can wait. All your accounts
            in one place, with your mail stored on this computer.
          </p>
          <div
            className="rise mt-8 flex flex-wrap items-center justify-center gap-2"
            style={order(1, 450)}
          >
            <Button variant="primary" autoFocus className="shine h-11! px-6!" onClick={onStart}>
              <Glyph name="mail" />
              Connect your email
            </Button>
            <Button variant="ghost" className="h-11! px-5!" onClick={onExplore}>
              <Glyph name="compass" />
              Look around first
            </Button>
          </div>
          <p
            className="rise mt-5 flex items-center gap-1.5 text-small text-ink-faint"
            style={order(2, 450)}
          >
            <LockKeyhole size={13} strokeWidth={1.75} aria-hidden />
            No VELORA servers and no tracking. Remote images stay blocked until you ask.
          </p>
        </div>
        <div className="welcome-stage mt-12 w-full max-w-[980px] shrink-0 max-[860px]:hidden">
          <AppPreview className="w-full" height={420} arriving />
        </div>
      </div>
    </main>
  );
}

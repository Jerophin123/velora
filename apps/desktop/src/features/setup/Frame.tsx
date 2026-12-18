import { clsx } from 'clsx';
import { ChevronDown } from 'lucide-react';
import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from 'react';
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

export function Brand({ draw = false, target = false }: { draw?: boolean; target?: boolean }) {
  return (
    <span className="flex items-center gap-2.5">
      {/* The start screen's mark lands here when this is the first screen. */}
      <span className="flex" data-splash-target={target || undefined}>
        <Logo draw={draw} />
      </span>
      <span className="font-semibold tracking-[0.14em]">VELORA</span>
    </span>
  );
}

/** Light that drifts slowly behind the setup, and a fine grid that fades out from the top. */
export function Backdrop() {
  return (
    <span aria-hidden className="setup-backdrop">
      <i />
      <i />
      <i />
      <span className="setup-grid" />
    </span>
  );
}

/** Where the last step was, so the next one knows which way to slide and where the bar was. */
let previous = -1;

/** The order of a part of the step, for .rise. */
export const order = (i: number, after = 0) =>
  ({ '--i': i, '--rise-after': `${after}ms` }) as CSSProperties;

function Progress({ at, from }: { at: number; from: number }) {
  // The bar starts where the last step left it, then moves to this one.
  const [shown, setShown] = useState(from);
  useEffect(() => {
    const frame = requestAnimationFrame(() => setShown(at));
    return () => cancelAnimationFrame(frame);
  }, [at]);
  return (
    <ol aria-label="Setup" className="flex items-center gap-1.5">
      {STEPS.map((entry, index) => (
        <li
          key={entry.step}
          aria-current={index === at ? 'step' : undefined}
          className="flex items-center"
        >
          <span className="sr-only">
            {entry.title}
            {index < at && ', done'}
          </span>
          <span
            aria-hidden
            className={clsx(
              'block h-1 rounded-full transition-all duration-500 ease-[cubic-bezier(0.3,0.9,0.3,1)]',
              index === shown ? 'w-9 bg-accent' : 'w-4',
              index < shown && 'bg-accent/45',
              index > shown && 'bg-line-strong',
            )}
          />
        </li>
      ))}
    </ol>
  );
}

interface TopBarProps {
  /** Whether the start screen's mark lands in the brand. Not when the page has a larger mark. */
  landing?: boolean;
  /** In the middle, usually the progress. */
  middle?: ReactNode;
  end?: ReactNode;
}

export function TopBar({ landing = true, middle, end }: TopBarProps) {
  return (
    <header className="relative z-10 grid h-16 shrink-0 grid-cols-[1fr_auto_1fr] items-center px-8 max-[640px]:px-5">
      <Brand draw target={landing} />
      <div className="justify-self-center">{middle}</div>
      <div className="justify-self-end text-small text-ink-faint">{end}</div>
    </header>
  );
}

interface FrameProps {
  step: SetupStep;
  title: string;
  intro?: ReactNode;
  children: ReactNode;
  /** Buttons that lead to other steps. They stay at the bottom of the window. */
  footer?: ReactNode;
}

/** One step: the progress above, the step in a single column, its buttons at the bottom. */
export function Frame({ step, title, intro, children, footer }: FrameProps) {
  const at = STEPS.findIndex((entry) => entry.step === step);
  const [before] = useState(() => (previous === -1 ? at : previous));
  const direction = at < before ? 'back' : 'forward';
  const [scroller, more] = useMore();
  useEffect(() => {
    previous = at;
  }, [at]);

  return (
    <main className="setup-canvas relative isolate flex h-full flex-col bg-ivory">
      <Backdrop />
      <TopBar
        middle={<Progress at={at} from={before} />}
        end={
          <span className="max-[860px]:hidden">
            Step {at + 1} of {STEPS.length}
            <span className="text-ink-soft"> · {STEPS[at]?.title}</span>
          </span>
        }
      />
      {/* The sheet never outgrows the window: a long step scrolls inside it, its buttons stay. */}
      <div className="flex min-h-0 flex-1 flex-col px-6 pt-[clamp(8px,4vh,56px)] pb-[clamp(12px,4vh,40px)] max-[640px]:px-3">
        <div
          key={step}
          className="setup-sheet step-enter relative mx-auto flex max-h-full min-h-0 w-full max-w-[660px] flex-col overflow-hidden rounded-[32px] border border-line bg-sheet shadow-float"
          data-direction={direction}
        >
          <div
            ref={scroller}
            data-more={more || undefined}
            className="setup-scroll min-h-0 flex-1 overflow-y-auto overscroll-contain px-10 pt-10 pb-9 max-[640px]:px-6 max-[640px]:pt-7"
          >
            <h1
              className="rise text-[clamp(28px,3.2vw,38px)] leading-[1.1] font-semibold tracking-[-0.03em] text-balance"
              style={order(0)}
            >
              {title}
            </h1>
            {intro && (
              <p
                className="rise mt-3 max-w-[52ch] text-read text-pretty text-ink-soft"
                style={order(1)}
              >
                {intro}
              </p>
            )}
            <div className="rise mt-8" style={order(2)}>
              {children}
            </div>
          </div>
          {more && (
            <button
              type="button"
              tabIndex={-1}
              aria-hidden
              className="more-chip press"
              onClick={() => {
                const box = scroller.current;
                box?.scrollBy({ top: box.clientHeight * 0.7, behavior: 'smooth' });
              }}
            >
              More
              <ChevronDown size={14} strokeWidth={2} />
            </button>
          )}
          {footer && (
            <div
              className="rise flex shrink-0 flex-wrap items-center gap-2 border-t border-line bg-sheet px-10 py-4 max-[640px]:px-6"
              style={order(3)}
            >
              {footer}
            </div>
          )}
        </div>
      </div>
    </main>
  );
}

/** Whether a step goes on below what can be seen. The bar is hidden, so this says so instead. */
function useMore() {
  const scroller = useRef<HTMLDivElement>(null);
  const [more, setMore] = useState(false);
  useEffect(() => {
    const box = scroller.current;
    if (!box) return;
    const measure = () => setMore(box.scrollHeight - box.scrollTop - box.clientHeight > 12);
    measure();
    const sizes = new ResizeObserver(measure);
    sizes.observe(box);
    if (box.firstElementChild) sizes.observe(box.firstElementChild);
    for (const child of box.children) sizes.observe(child);
    const changes = new MutationObserver(measure);
    changes.observe(box, { childList: true, subtree: true });
    box.addEventListener('scroll', measure, { passive: true });
    return () => {
      sizes.disconnect();
      changes.disconnect();
      box.removeEventListener('scroll', measure);
    };
  }, []);
  return [scroller, more] as const;
}

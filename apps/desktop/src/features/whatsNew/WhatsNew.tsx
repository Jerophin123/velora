import { useEffect, useRef, useState, type ReactNode } from 'react';
import { Button } from '@/components/ui/Button';
import { Glyph } from '@/components/ui/Glyph';
import { order, TopBar } from '@/features/setup/Frame';
import type { Change, Release, Shot } from './releases';

interface WhatsNewProps {
  version: string;
  release: Release;
  /** Goes on to VELORA, with the tour if asked for. */
  onDone: (tour: boolean) => void;
}

type Page = { kind: 'intro' } | { kind: 'feature'; change: Change } | { kind: 'rest' };

/**
 * Shown once after an update, page by page like the setup: what the version is about, each new
 * thing on its own, then the smaller changes together.
 */
export function WhatsNew({ version, release, onDone }: WhatsNewProps) {
  const pages: Page[] = [
    { kind: 'intro' },
    ...release.added.map((change) => ({ kind: 'feature' as const, change })),
    ...(release.changed.length + release.fixed.length > 0 ? [{ kind: 'rest' as const }] : []),
  ];
  const [at, setAt] = useState(0);
  const [direction, setDirection] = useState<'forward' | 'back'>('forward');
  const last = at === pages.length - 1;
  const page = pages[at] ?? pages[0];
  const next = useRef<HTMLButtonElement>(null);

  const go = (to: number) => {
    if (to < 0 || to >= pages.length) return;
    setDirection(to < at ? 'back' : 'forward');
    setAt(to);
  };

  useEffect(() => next.current?.focus({ preventScroll: true }), [at]);
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'ArrowRight') go(at + 1);
      else if (event.key === 'ArrowLeft') go(at - 1);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  });

  return (
    <main
      aria-label="What is new"
      className="setup-canvas relative isolate flex h-full flex-col bg-ivory"
    >
      <TopBar
        landing={false}
        end={
          last ? (
            <span className="text-ink-faint">Updated to {version}</span>
          ) : (
            <button
              type="button"
              onClick={() => onDone(false)}
              className="rounded-control px-2 py-1 text-ink-faint hover:text-ink"
            >
              Skip to VELORA
            </button>
          )
        }
      />
      <div className="flex min-h-0 flex-1 flex-col px-6 pt-[clamp(8px,5vh,64px)] pb-[clamp(12px,4vh,40px)] max-[640px]:px-3">
        <section
          key={at}
          aria-label={`Page ${at + 1} of ${pages.length}`}
          className="step-enter mx-auto flex max-h-full min-h-0 w-full max-w-[680px] flex-col overflow-hidden rounded-[32px] border border-line bg-sheet shadow-float"
          data-direction={direction}
        >
          <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-10 pt-9 pb-8 max-[640px]:px-6">
            {page?.kind === 'intro' && <Intro version={version} release={release} />}
            {page?.kind === 'feature' && (
              <Feature
                change={page.change}
                count={`New in ${version} · ${at} of ${release.added.length}`}
              />
            )}
            {page?.kind === 'rest' && <Rest release={release} />}
          </div>
          <footer className="flex shrink-0 flex-wrap items-center gap-2 border-t border-line px-10 py-4 max-[640px]:px-6">
            <ol className="mr-auto flex gap-1.5" aria-hidden>
              {pages.map((_, index) => (
                <li
                  key={index}
                  className={`h-1.5 rounded-full transition-all duration-300 ${index === at ? 'w-5 bg-accent' : 'w-1.5 bg-line-strong'}`}
                />
              ))}
            </ol>
            {at > 0 && (
              <Button variant="ghost" onClick={() => go(at - 1)}>
                <Glyph name="back" />
                Back
              </Button>
            )}
            {last ? (
              <>
                <Button onClick={() => onDone(true)}>
                  <Glyph name="compass" />
                  Show me around
                </Button>
                <Button ref={next} variant="primary" onClick={() => onDone(false)}>
                  <Glyph name="enter" />
                  Continue to VELORA
                </Button>
              </>
            ) : (
              <Button ref={next} variant="primary" onClick={() => go(at + 1)}>
                <Glyph name="forward" />
                {at === 0 ? 'See what is new' : 'Next'}
              </Button>
            )}
          </footer>
        </section>
      </div>
    </main>
  );
}

function Intro({ version, release }: { version: string; release: Release }) {
  return (
    <>
      <p className="rise text-small text-ink-faint tabular-nums" style={order(0)}>
        VELORA {version} · {release.date}
      </p>
      <h1
        className="rise mt-3 text-[clamp(28px,3.4vw,38px)] leading-[1.1] font-semibold tracking-[-0.03em] text-balance"
        style={order(1)}
      >
        {release.headline}
      </h1>
      <p className="rise mt-4 text-read text-pretty text-ink-soft" style={order(2)}>
        {release.intro}
      </p>
      {release.shot && (
        <Picture
          shot={release.shot}
          index={3}
          note="Pictures here show VELORA with made-up mail."
        />
      )}
    </>
  );
}

function Feature({ change, count }: { change: Change; count: string }) {
  return (
    <>
      <p className="rise text-small text-accent" style={order(0)}>
        {count}
      </p>
      <h2
        className="rise mt-2 text-[clamp(24px,2.8vw,30px)] leading-[1.15] font-semibold tracking-[-0.02em] text-balance"
        style={order(1)}
      >
        {change.lead?.replace(/\.$/, '') ?? change.text}
      </h2>
      {change.lead && (
        <p className="rise mt-3 text-read text-pretty text-ink-soft" style={order(2)}>
          {change.text}
        </p>
      )}
      {change.shot && <Picture shot={change.shot} index={3} />}
    </>
  );
}

function Rest({ release }: { release: Release }) {
  const parts = [
    ['Changed', release.changed],
    ['Fixed', release.fixed],
  ] as const;
  return (
    <>
      <h2
        className="rise text-[clamp(24px,2.8vw,30px)] leading-[1.15] font-semibold tracking-[-0.02em]"
        style={order(0)}
      >
        And a few smaller things
      </h2>
      {release.shots && (
        <div className="rise mt-6 grid grid-cols-2 gap-3" style={order(1)}>
          {release.shots.map((shot) => (
            <img
              key={shot.src}
              src={shot.src}
              alt={shot.alt}
              decoding="async"
              className="aspect-[16/10] w-full rounded-[10px] border border-line-strong object-cover object-top shadow-panel"
            />
          ))}
        </div>
      )}
      {parts.map(
        ([title, changes], index) =>
          changes.length > 0 && (
            <List key={title} title={title} index={index + 2}>
              {changes.map((change) => (
                <li key={change.text} className="pl-1">
                  {change.lead && <strong className="font-semibold">{change.lead} </strong>}
                  {change.text}
                </li>
              ))}
            </List>
          ),
      )}
    </>
  );
}

function List({ title, index, children }: { title: string; index: number; children: ReactNode }) {
  return (
    <section className="rise mt-7" style={order(index)}>
      <h3 className="border-b border-line pb-2 text-small font-semibold text-ink-soft">{title}</h3>
      <ul className="mt-3 flex list-disc flex-col gap-2.5 pl-5 text-pretty text-ink-soft marker:text-ink-faint">
        {children}
      </ul>
    </section>
  );
}

/** A picture of VELORA, framed like a window. */
function Picture({ shot, index, note }: { shot: Shot; index: number; note?: string }) {
  return (
    <figure className="rise mt-6" style={order(index)}>
      <img
        src={shot.src}
        alt={shot.alt}
        decoding="async"
        className="max-h-[38vh] w-full rounded-[14px] border border-line-strong object-cover object-top shadow-panel"
      />
      {note && <figcaption className="mt-2 text-small text-ink-faint">{note}</figcaption>}
    </figure>
  );
}

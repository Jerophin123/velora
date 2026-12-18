import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import { Button } from '@/components/ui/Button';
import { Glyph } from '@/components/ui/Glyph';
import { Kbd } from '@/components/ui/Kbd';
import { keyLabel, useKeys, type ActionName } from '@/features/shortcuts/shortcuts';

interface Stop {
  /** The `data-tour` of what it points at. Without one the card stands in the middle. */
  target?: string;
  title: string;
  text: string;
  shortcut?: ActionName;
}

const STOPS: Stop[] = [
  {
    title: 'Welcome to VELORA',
    text: 'A short look at the buttons you will use most. It takes a minute, and you can leave at any time with Esc.',
  },
  {
    target: 'write',
    title: 'Write',
    text: 'Starts a new message. It opens below what you are reading, so you can look things up while you write.',
    shortcut: 'compose',
  },
  {
    target: 'search',
    title: 'Search all mail',
    text: 'Finds messages, people and attachments in every account at once.',
    shortcut: 'searchAll',
  },
  {
    target: 'ask',
    title: 'Ask VELORA',
    text: 'Ask about your mail in your own words, or let it do a task for you. Choose an assistant under Settings → Assistant.',
    shortcut: 'ask',
  },
  {
    target: 'places',
    title: 'Where your mail is',
    text: 'The Command Centre shows what needs you today. All inboxes, Priority and Follow-ups gather the mail of every account.',
  },
  {
    target: 'accounts',
    title: 'Your accounts',
    text: 'Each account with its own folders. The arrow beside an account opens them.',
  },
  {
    target: 'content',
    title: 'Reading and overview',
    text: 'Lists, messages and the Command Centre open here. Arrange decides what the Command Centre shows.',
  },
  {
    target: 'tools',
    title: 'Focus, settings and shortcuts',
    text: 'Focus Mode hides all but your priority mail for a while. The gear opens Settings, the keyboard lists every shortcut.',
    shortcut: 'settings',
  },
  {
    title: 'One key for everything',
    text: 'Press it anywhere to go to a place or run an action by typing its name. Settings → About shows this tour again.',
    shortcut: 'palette',
  },
];

const GAP = 14;
const MARGIN = 12;
const PAD = 6;
const BORDER = 1;

function find(stop: Stop): HTMLElement | null {
  if (!stop.target) return null;
  const element = document.querySelector<HTMLElement>(`[data-tour='${stop.target}']`);
  return element && element.getClientRects().length > 0 ? element : null;
}

/** Shows the main controls one after the other, each under a light. */
export function Tour({ onEnd }: { onEnd: () => void }) {
  const keys = useKeys();
  // What is not on screen, for example the accounts before there are any, is left out. Asked
  // once the rest of the window is there.
  const [stops, setStops] = useState<Stop[]>([]);
  useEffect(() => {
    const frame = requestAnimationFrame(() =>
      setStops(STOPS.filter((stop) => !stop.target || find(stop))),
    );
    return () => cancelAnimationFrame(frame);
  }, []);
  const [index, setIndex] = useState(0);
  const [rect, setRect] = useState<DOMRect | null>(null);
  const [card, setCard] = useState({ width: 360, height: 220 });
  const cardRef = useRef<HTMLDivElement>(null);
  const contentRef = useRef<HTMLDivElement>(null);
  const nextRef = useRef<HTMLButtonElement>(null);
  const stop = stops[index];
  const last = index === stops.length - 1;

  useLayoutEffect(() => {
    const element = stop ? find(stop) : null;
    element?.scrollIntoView({ block: 'nearest' });
    const measure = () => setRect(element ? element.getBoundingClientRect() : null);
    measure();
    window.addEventListener('resize', measure);
    return () => window.removeEventListener('resize', measure);
  }, [stop]);

  // The card takes the height of its words, and glides to it, so a longer text does not jump.
  const ready = stops.length > 0;
  useEffect(() => {
    const box = cardRef.current;
    const content = contentRef.current;
    if (!box || !content) return;
    const measure = () =>
      setCard({ width: box.offsetWidth, height: content.offsetHeight + BORDER * 2 });
    const sizes = new ResizeObserver(measure);
    sizes.observe(content);
    return () => sizes.disconnect();
  }, [ready]);

  useLayoutEffect(() => {
    nextRef.current?.focus();
  }, [index, ready]);

  const go = (to: number) => (to >= stops.length ? onEnd() : setIndex(Math.max(0, to)));

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') onEnd();
      else if (event.key === 'ArrowRight') go(index + 1);
      else if (event.key === 'ArrowLeft') go(index - 1);
      else return;
      event.preventDefault();
      event.stopPropagation();
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  });

  if (!stop) return null;
  const shortcut = stop.shortcut && keyLabel(keys[stop.shortcut]);
  const light: CSSProperties | undefined = rect
    ? {
        top: rect.top - PAD,
        left: rect.left - PAD,
        width: rect.width + PAD * 2,
        height: rect.height + PAD * 2,
      }
    : undefined;

  return (
    <div className="tour fixed inset-0 z-50" data-centred={rect ? undefined : ''}>
      {/* Holds back clicks on the rest, so the tour is not left half way by accident. */}
      <div className="absolute inset-0" onClick={() => go(index + 1)} />
      <div className="tour-light" style={light} aria-hidden />
      <div
        ref={cardRef}
        role="dialog"
        aria-modal="true"
        aria-labelledby="tour-title"
        aria-describedby="tour-text"
        className="tour-card glass absolute w-[360px] max-w-[calc(100vw-24px)] overflow-hidden rounded-[26px] border border-line-strong text-ink shadow-float"
        style={{ ...place(rect, card), height: card.height }}
      >
        <div ref={contentRef} className="p-5">
          <div key={index} className="tour-step">
            <div className="flex items-center justify-between gap-3">
              <p className="text-small font-medium text-accent">
                {index === 0 ? 'Tour' : `${index} of ${stops.length - 1}`}
              </p>
              {!last && (
                <button
                  type="button"
                  onClick={onEnd}
                  className="-my-1 rounded-control px-1.5 py-1 text-small text-ink-faint hover:text-ink"
                >
                  Skip tour
                </button>
              )}
            </div>
            <h2 id="tour-title" className="mt-1 text-[17px] font-semibold tracking-[-0.01em]">
              {stop.title}
            </h2>
            <p id="tour-text" className="mt-1.5 text-pretty text-ink-soft">
              {stop.text}
            </p>
            {shortcut && (
              <p className="mt-3 flex items-center gap-2 text-small text-ink-faint">
                Shortcut <Kbd>{shortcut}</Kbd>
              </p>
            )}
          </div>
          <div className="mt-5 flex items-center gap-1.5">
            <ol className="mr-auto flex gap-1" aria-hidden>
              {stops.map((entry, at) => (
                <li
                  key={entry.title}
                  className={`h-1.5 rounded-full transition-all duration-300 ${at === index ? 'w-5 bg-accent' : 'w-1.5 bg-line-strong'}`}
                />
              ))}
            </ol>
            {index > 0 && (
              <Button variant="secondary" onClick={() => go(index - 1)}>
                <Glyph name="back" />
                Back
              </Button>
            )}
            <Button ref={nextRef} variant="primary" onClick={() => go(index + 1)}>
              <Glyph name={last ? 'enter' : 'forward'} />
              {index === 0 ? 'Start' : last ? 'Done' : 'Next'}
            </Button>
          </div>
        </div>
      </div>
    </div>
  );
}

/** Beside what is lit if there is room, else below or above it; in the middle without it. */
function place(rect: DOMRect | null, card: { width: number; height: number }): CSSProperties {
  const width = window.innerWidth;
  const height = window.innerHeight;
  if (!rect) {
    return { left: (width - card.width) / 2, top: (height - card.height) / 2 };
  }
  const clampX = (x: number) => Math.min(Math.max(x, MARGIN), width - card.width - MARGIN);
  const clampY = (y: number) => Math.min(Math.max(y, MARGIN), height - card.height - MARGIN);
  if (rect.right + PAD + GAP + card.width + MARGIN <= width && rect.width < width / 2) {
    return {
      left: rect.right + PAD + GAP,
      top: clampY(rect.top + rect.height / 2 - card.height / 2),
    };
  }
  if (rect.bottom + PAD + GAP + card.height + MARGIN <= height) {
    return { left: clampX(rect.left), top: rect.bottom + PAD + GAP };
  }
  if (rect.top - PAD - GAP - card.height >= MARGIN) {
    return { left: clampX(rect.left), top: rect.top - PAD - GAP - card.height };
  }
  // Large, like the content: the card stands inside it.
  return {
    left: clampX(rect.left + rect.width / 2 - card.width / 2),
    top: clampY(rect.top + rect.height / 2 - card.height / 2),
  };
}

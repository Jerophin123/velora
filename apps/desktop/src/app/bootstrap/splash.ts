/*
 * The start screen of index.html, and how it hands over to the first real screen.
 *
 * While it shows, <html data-splash> holds back the entrance animations underneath, so they play
 * for the person and not behind the cover. When the first screen has a mark with
 * data-splash-target, the splash mark flies into its place while the cover dissolves; otherwise the
 * cover simply fades.
 */

/** The mark is drawn in at least this long, so a fast start does not flash. */
const MIN_SHOWN_MS = 700;
const FLIGHT_MS = 760;
/** How long to look for the place to land, for screens that need a moment for their data. */
const LOOK_FOR_MS = 400;

const reduced = () =>
  document.documentElement.hasAttribute('data-reduce-motion') ||
  window.matchMedia('(prefers-reduced-motion: reduce)').matches;

export function dismissSplash() {
  const splash = document.getElementById('splash');
  if (!splash || splash.dataset['leaving'] !== undefined) return;
  splash.dataset['leaving'] = '';
  const wait = Math.max(0, MIN_SHOWN_MS - performance.now());
  window.setTimeout(() => findTarget(performance.now(), (target) => leave(splash, target)), wait);
}

function findTarget(started: number, then: (target: HTMLElement | null) => void) {
  const target = document.querySelector<HTMLElement>('[data-splash-target]');
  if (target || performance.now() - started > LOOK_FOR_MS) then(target);
  else requestAnimationFrame(() => findTarget(started, then));
}

function leave(splash: HTMLElement, target: HTMLElement | null) {
  const root = document.documentElement;
  const mark = splash.querySelector('svg');
  const done = () => {
    splash.remove();
    if (target) target.style.visibility = '';
  };
  // The screen underneath starts arriving as the cover goes.
  root.removeAttribute('data-splash');
  if (reduced()) return done();

  if (target && mark) {
    const from = mark.getBoundingClientRect();
    const to = (target.querySelector('svg') ?? target).getBoundingClientRect();
    const scale = to.width / from.width;
    const x = to.left + to.width / 2 - (from.left + from.width / 2);
    const y = to.top + to.height / 2 - (from.top + from.height / 2);
    // The mark that lands is already drawn: only the flying one is seen until it arrives.
    target.dataset['landed'] = '';
    target.style.visibility = 'hidden';
    splash.dataset['flying'] = '';
    mark.style.transform = `translate(${x}px, ${y}px) scale(${scale})`;
    window.setTimeout(done, FLIGHT_MS);
    return;
  }
  splash.dataset['fading'] = '';
  window.setTimeout(done, 300);
}

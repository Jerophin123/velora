import '@testing-library/jest-dom/vitest';
import { cleanup, configure } from '@testing-library/react';
import { afterEach, vi } from 'vitest';

afterEach(cleanup);
// The first test that opens a screen also waits for its code to load.
configure({ asyncUtilTimeout: 5000 });

// Layout APIs that jsdom does not provide.
Element.prototype.scrollIntoView = () => undefined;
Element.prototype.scrollTo = () => undefined;
Object.assign(HTMLDialogElement.prototype, {
  showModal(this: HTMLDialogElement) {
    this.open = true;
  },
  close(this: HTMLDialogElement) {
    this.open = false;
  },
});
// jsdom hides everything with this attribute, whether it is open or not.
Object.assign(HTMLElement.prototype, {
  showPopover(this: HTMLElement) {
    this.removeAttribute('popover');
  },
  hidePopover(this: HTMLElement) {
    this.setAttribute('popover', 'manual');
  },
});
// Gives lists that only draw what is in sight something to fill.
const size = (value: number) => ({ configurable: true, get: () => value });
Object.defineProperties(HTMLElement.prototype, {
  clientHeight: size(900),
  clientWidth: size(400),
  offsetHeight: size(900),
  offsetWidth: size(400),
});
vi.stubGlobal(
  'ResizeObserver',
  class {
    observe = () => undefined;
    unobserve = () => undefined;
    disconnect = () => undefined;
  },
);
// The text editor asks where things are.
const NOWHERE = new DOMRect(0, 0, 0, 0);
Object.assign(Range.prototype, {
  getBoundingClientRect: () => NOWHERE,
  getClientRects: () => [NOWHERE],
});
document.elementFromPoint = () => null;

/** Window width used to answer `min-width` and `max-width` media queries. */
export const viewport = { width: 1280, dark: false };

vi.stubGlobal('matchMedia', (query: string) => {
  const min = /min-width: (\d+)px/.exec(query)?.[1];
  const max = /max-width: (\d+)px/.exec(query)?.[1];
  const matches = query.includes('prefers-color-scheme')
    ? viewport.dark
    : viewport.width >= Number(min ?? 0) && viewport.width <= Number(max ?? Infinity);
  return { matches, addEventListener: () => undefined, removeEventListener: () => undefined };
});

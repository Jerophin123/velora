import { useEffect, useState } from 'react';

const reduced = () =>
  document.documentElement.hasAttribute('data-reduce-motion') ||
  window.matchMedia('(prefers-reduced-motion: reduce)').matches;

/**
 * Keeps something on screen for `ms` after it went, so that it can animate away with CSS. A new
 * value replaces the old one at once; while it leaves, it stays as it was. `same` tells new values
 * from ones that only look new, such as objects made again on each render.
 */
export function usePresence<T>(
  value: T | null,
  ms: number,
  same: (a: T, b: T) => boolean = Object.is,
): { shown: T | null; leaving: boolean } {
  const [shown, setShown] = useState(value);
  const [leaving, setLeaving] = useState(false);
  // Adjusting state while rendering, as React describes for values derived from props.
  if (value !== null && (shown === null || leaving || !same(value, shown))) {
    setShown(value);
    setLeaving(false);
  } else if (value === null && shown !== null && !leaving) {
    setLeaving(true);
  }
  useEffect(() => {
    if (!leaving) return;
    const timer = window.setTimeout(
      () => {
        setShown(null);
        setLeaving(false);
      },
      reduced() ? 0 : ms,
    );
    return () => window.clearTimeout(timer);
  }, [leaving, ms]);
  return { shown, leaving };
}

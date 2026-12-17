import { useEffect, useState } from 'react';
import { desktopWindow } from '@/lib/tauri/window';
import { Logo } from './Logo';

/** Available during setup and startup errors, before the application core is ready. */
export function WindowBar() {
  const [maximized, setMaximized] = useState(false);
  useEffect(() => {
    if (!desktopWindow) return;
    const frame = desktopWindow;
    let active = true;
    const sync = () =>
      void frame.isMaximized().then((value) => {
        if (active) setMaximized(value);
      });
    sync();
    window.addEventListener('resize', sync);
    return () => {
      active = false;
      window.removeEventListener('resize', sync);
    };
  }, []);
  const frame = desktopWindow;
  if (!frame) return null;
  const toggle = maximized ? 'Restore window' : 'Maximize window';
  return (
    <header
      aria-label="Window controls"
      className="window-bar flex shrink-0 items-stretch bg-desk text-ink"
    >
      <div data-tauri-drag-region className="flex min-w-0 flex-1 items-center pl-5">
        <span className="pointer-events-none flex items-center gap-2 text-small font-semibold tracking-[0.15em]">
          <Logo size={19} />
          VELORA
        </span>
      </div>
      <button
        type="button"
        aria-label="Minimize window"
        title="Minimize"
        onClick={() => void frame.minimize()}
      >
        <svg viewBox="0 0 16 16" aria-hidden>
          <path d="M2.5 9.5h11" />
        </svg>
      </button>
      <button
        type="button"
        aria-label={toggle}
        title={toggle}
        onClick={() => void frame.toggleMaximize()}
      >
        <svg viewBox="0 0 16 16" aria-hidden>
          {maximized ? (
            <>
              <rect x="2.5" y="5.5" width="8" height="8" rx="1.25" />
              <path d="M5.5 5.5V4q0-1.5 1.5-1.5h5q1.5 0 1.5 1.5v5q0 1.5-1.5 1.5h-1.5" />
            </>
          ) : (
            <rect x="3" y="3" width="10" height="10" rx="1.5" />
          )}
        </svg>
      </button>
      <button
        type="button"
        aria-label="Close window"
        title="Close"
        className="window-close"
        onClick={() => void frame.close()}
      >
        <svg viewBox="0 0 16 16" aria-hidden>
          <path d="m3 3 10 10M13 3 3 13" />
        </svg>
      </button>
    </header>
  );
}

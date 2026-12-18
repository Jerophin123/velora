import { Monitor, Server } from 'lucide-react';

/** A ring that draws itself, a check that follows, and a ring that spreads out. No plate. */
export function DoneBadge({ size = 56 }: { size?: number }) {
  return (
    <span
      aria-hidden
      className="done-badge shrink-0 rounded-full text-accent"
      style={{ width: size, height: size }}
    >
      <svg
        width={size}
        height={size}
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={1.5}
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <circle
          pathLength={1}
          className="draw-in"
          cx="12"
          cy="12"
          r="10.5"
          transform="rotate(-90 12 12)"
        />
        <path pathLength={1} className="draw-in [--draw-after:380ms]" d="M7.5 12.3l3 3L16.5 9" />
      </svg>
    </span>
  );
}

/** This computer and the server, with something going back and forth between them. */
export function Linking() {
  return (
    <span aria-hidden className="flex w-full max-w-[260px] items-center gap-3 text-accent">
      <Monitor className="link-end shrink-0" size={22} strokeWidth={1.75} />
      <span className="link-line flex-1" />
      <Server className="link-end shrink-0" size={22} strokeWidth={1.75} />
    </span>
  );
}

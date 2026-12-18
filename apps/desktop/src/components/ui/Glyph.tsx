import type { ReactNode } from 'react';

/*
 * Icons whose parts move to show what their button does: a bell rings, a lid lifts, an arrow
 * turns. They move while the button is pointed at or focused, once when it becomes the current
 * page, and for as long as `busy` is on. glyphs.css has the movements; "reduce motion" stops them,
 * so a movement never carries meaning of its own.
 */

const GLYPHS = {
  // Places in the settings.
  accounts: (
    <>
      <circle className="g-head" cx="12" cy="8" r="4" />
      <path d="M4.5 20.5a7.5 7.5 0 0 1 15 0" />
    </>
  ),
  general: (
    <>
      <path d="M3.5 6h17M3.5 12h17M3.5 18h17" />
      <circle className="g-knob-a" cx="8" cy="6" r="2.2" fill="currentColor" />
      <circle className="g-knob-b" cx="15.5" cy="12" r="2.2" fill="currentColor" />
      <circle className="g-knob-c" cx="10" cy="18" r="2.2" fill="currentColor" />
    </>
  ),
  workspace: (
    <>
      <rect x="3" y="4" width="18" height="16" rx="2.5" />
      <path className="g-divider" d="M9 4v16" />
      <path className="g-rows" d="M12.5 9h5M12.5 12.5h3.5" />
    </>
  ),
  bell: (
    <>
      <path className="g-bell" d="M6 16.5V11a6 6 0 0 1 12 0v5.5l1.5 1.8h-15z" />
      <path className="g-clapper" d="M10 20.5a2 2 0 0 0 4 0" />
    </>
  ),
  keyboard: (
    <>
      <rect x="2.5" y="6" width="19" height="12.5" rx="2.2" />
      <path className="g-key-a" d="M6.5 10h.01" />
      <path className="g-key-b" d="M10.5 10h.01" />
      <path className="g-key-c" d="M14.5 10h.01" />
      <path className="g-key-d" d="M17.5 10h.01" />
      <path className="g-space" d="M8 14.5h8" />
    </>
  ),
  tag: (
    <g className="g-tag">
      <path d="M3.5 11.8V5A1.5 1.5 0 0 1 5 3.5h6.8l8.4 8.4a1.5 1.5 0 0 1 0 2.1l-6.2 6.2a1.5 1.5 0 0 1-2.1 0z" />
      <circle cx="8" cy="8" r="1.3" />
    </g>
  ),
  sparkles: (
    <>
      <path
        className="g-star-big"
        d="M11 3.5l1.8 5.2 5.2 1.8-5.2 1.8L11 17.5l-1.8-5.2L4 10.5l5.2-1.8z"
      />
      <path className="g-star-small" d="M18.5 15l.8 2.2 2.2.8-2.2.8-.8 2.2-.8-2.2-2.2-.8 2.2-.8z" />
    </>
  ),
  shield: (
    <>
      <path d="M12 3l7.5 3v5.5c0 4.5-3.2 8.2-7.5 9.5-4.3-1.3-7.5-5-7.5-9.5V6z" />
      <path className="g-draw" pathLength={1} d="M8.8 12.2l2.3 2.3 4.2-4.4" />
    </>
  ),
  database: (
    <>
      <ellipse className="g-lid-top" cx="12" cy="5.5" rx="7.5" ry="2.5" />
      <path d="M4.5 5.5v13c0 1.4 3.4 2.5 7.5 2.5s7.5-1.1 7.5-2.5v-13" />
      <path className="g-layer" d="M4.5 12c0 1.4 3.4 2.5 7.5 2.5s7.5-1.1 7.5-2.5" />
    </>
  ),
  scale: (
    <>
      <path d="M12 4v16.5M8 20.5h8" />
      <g className="g-beam">
        <path d="M4.5 7h15" />
        <path d="M2.5 13.5a2.5 2.5 0 0 0 5 0L5 7.5zM16.5 13.5a2.5 2.5 0 0 0 5 0L19 7.5z" />
      </g>
    </>
  ),
  info: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11.5v5" />
      <circle className="g-dot" cx="12" cy="8" r="0.6" fill="currentColor" />
    </>
  ),

  // Actions.
  plus: <path className="g-spin-quarter" d="M12 5v14M5 12h14" />,
  pencil: (
    <>
      <g className="g-pencil">
        <path d="M15.5 4.5l4 4L9 19l-5 1 1-5z" />
        <path d="M13.5 6.5l4 4" />
      </g>
      <path className="g-draw" pathLength={1} d="M13 20.5h7" />
    </>
  ),
  pulse: <path className="g-draw" pathLength={1} d="M3 12h4l2.5-6 4 12 2.5-6H21" />,
  userPlus: (
    <>
      <circle cx="9.5" cy="8" r="3.5" />
      <path d="M3 20a6.5 6.5 0 0 1 13 0" />
      <path className="g-spin-quarter g-origin-plus" d="M19 8.5v6M16 11.5h6" />
    </>
  ),
  star: (
    <path
      className="g-pop"
      d="M12 3.5l2.6 5.3 5.9.9-4.2 4.1 1 5.8-5.3-2.8-5.3 2.8 1-5.8-4.2-4.1 5.9-.9z"
    />
  ),
  trash: (
    <>
      <g className="g-lid">
        <path d="M4 7h16" />
        <path d="M9.5 7V4.5h5V7" />
      </g>
      <path d="M6 7l1 13h10l1-13M10 11v5.5M14 11v5.5" />
    </>
  ),
  refresh: (
    <g className="g-spin">
      <path d="M19.5 12a7.5 7.5 0 1 1-2.2-5.3" />
      <path d="M19.5 4v4h-4" />
    </g>
  ),
  undo: (
    <g className="g-spin-back">
      <path d="M4.5 12a7.5 7.5 0 1 0 2.2-5.3" />
      <path d="M4.5 4v4h4" />
    </g>
  ),
  download: (
    <>
      <g className="g-drop">
        <path d="M12 4v11" />
        <path d="M7.5 10.5L12 15l4.5-4.5" />
      </g>
      <path d="M4 17.5V20h16v-2.5" />
    </>
  ),
  upload: (
    <>
      <g className="g-lift">
        <path d="M12 15V4" />
        <path d="M7.5 8.5L12 4l4.5 4.5" />
      </g>
      <path d="M4 17.5V20h16v-2.5" />
    </>
  ),
  key: (
    <g className="g-turn">
      <circle cx="8" cy="15.5" r="4" />
      <path d="M10.9 12.6L19.5 4M16.5 7l2.5 2.5M14 9.5l1.8 1.8" />
    </g>
  ),
  lock: (
    <>
      <rect x="5" y="11" width="14" height="9.5" rx="2" />
      <path className="g-shackle" d="M8 11V8a4 4 0 0 1 8 0v3" />
    </>
  ),
  external: (
    <>
      <path d="M18 13.5V19a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5.5" />
      <g className="g-out">
        <path d="M14 4h6v6" />
        <path d="M20 4l-9 9" />
      </g>
    </>
  ),
  list: (
    <>
      <path className="g-row-a" d="M9 6.5h11" />
      <path className="g-row-b" d="M9 12h11" />
      <path className="g-row-c" d="M9 17.5h11" />
      <path d="M4.5 6.5h.01M4.5 12h.01M4.5 17.5h.01" />
    </>
  ),
  forward: (
    <g className="g-nudge">
      <path d="M5 12h13" />
      <path d="M13 6.5l5.5 5.5-5.5 5.5" />
    </g>
  ),
  back: (
    <g className="g-nudge-back">
      <path d="M19 12H6" />
      <path d="M11 6.5L5.5 12l5.5 5.5" />
    </g>
  ),
  mail: (
    <>
      <rect x="3" y="5.5" width="18" height="13" rx="2.5" />
      <path className="g-flap" d="M3.5 7l8.5 6.5L20.5 7" />
    </>
  ),
  compass: (
    <>
      <circle cx="12" cy="12" r="9" />
      <path
        className="g-needle"
        d="M15.5 8.5l-2 5-5 2 2-5z"
        fill="currentColor"
        fillOpacity={0.25}
      />
    </>
  ),
  enter: (
    <>
      <path d="M14 4h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-4" />
      <g className="g-nudge">
        <path d="M3.5 12H14" />
        <path d="M10 8l4 4-4 4" />
      </g>
    </>
  ),
  skip: (
    <g className="g-nudge">
      <path d="M5 6.5l6 5.5-6 5.5" />
      <path d="M12 6.5l6 5.5-6 5.5" />
    </g>
  ),
  grid: (
    <>
      <rect className="g-tile-a" x="4" y="4" width="7" height="7" rx="1.5" />
      <rect x="13" y="4" width="7" height="7" rx="1.5" />
      <rect x="4" y="13" width="7" height="7" rx="1.5" />
      <rect className="g-tile-d" x="13" y="13" width="7" height="7" rx="1.5" />
    </>
  ),
} satisfies Record<string, ReactNode>;

export type GlyphName = keyof typeof GLYPHS;

interface GlyphProps {
  name: GlyphName;
  size?: number;
  /** Keeps moving, for something that is under way. */
  busy?: boolean;
  className?: string;
}

export function Glyph({ name, size = 16, busy = false, className }: GlyphProps) {
  return (
    <svg
      aria-hidden
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={1.75}
      strokeLinecap="round"
      strokeLinejoin="round"
      data-busy={busy || undefined}
      className={className ? `glyph ${className}` : 'glyph'}
    >
      {GLYPHS[name]}
    </svg>
  );
}

import { useRef } from 'react';
import { clampListWidth, LIST_WIDTH } from '@/lib/validation/settings';

const STEP = 16;

interface SplitterProps {
  width: number;
  /** Called continuously while dragging. */
  onResize: (width: number) => void;
  /** Called once when the width should be saved. */
  onCommit: (width: number) => void;
}

export function Splitter({ width, onResize, onCommit }: SplitterProps) {
  const drag = useRef<{ x: number; width: number } | null>(null);

  const finish = () => {
    if (!drag.current) return;
    drag.current = null;
    onCommit(width);
  };

  return (
    <div
      role="separator"
      tabIndex={0}
      aria-label="Message list width"
      aria-orientation="vertical"
      aria-valuenow={width}
      aria-valuemin={LIST_WIDTH.min}
      aria-valuemax={LIST_WIDTH.max}
      onPointerDown={(event) => {
        event.currentTarget.setPointerCapture(event.pointerId);
        drag.current = { x: event.clientX, width };
      }}
      onPointerMove={(event) => {
        if (!drag.current) return;
        onResize(clampListWidth(drag.current.width + event.clientX - drag.current.x));
      }}
      onPointerUp={finish}
      onLostPointerCapture={finish}
      onKeyDown={(event) => {
        const step = { ArrowLeft: -STEP, ArrowRight: STEP }[event.key];
        if (!step) return;
        event.preventDefault();
        const next = clampListWidth(width + step);
        onResize(next);
        onCommit(next);
      }}
      className="group relative z-10 -mx-1 w-[9px] shrink-0 cursor-col-resize touch-none focus-visible:outline-none"
    >
      <div className="mx-auto h-full w-px bg-line transition duration-150 group-hover:bg-accent group-focus-visible:w-[3px] group-focus-visible:bg-accent" />
    </div>
  );
}

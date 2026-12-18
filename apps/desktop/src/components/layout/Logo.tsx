/**
 * The VELORA mark: the folded V, its outer stroke carried up and down at both sides into the M of
 * mail, and the smaller V folded inside it in the accent colour. The same drawing, on the same 1024
 * grid, is apps/desktop-shell/icons/icon.svg and the start screen in index.html. With `draw` it draws
 * itself in once, in one stroke.
 */
export const MARK = {
  viewBox: '208 298 608 432',
  sides: 'M248 690V338L512 690 776 338V690',
  flap: 'M404 338 512 482 620 338',
} as const;

export function Logo({ size = 22, draw = false }: { size?: number; draw?: boolean }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox={MARK.viewBox}
      fill="none"
      strokeWidth={76}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
    >
      <path
        d={MARK.sides}
        stroke="var(--ink)"
        pathLength={1}
        className={draw ? 'draw-in' : undefined}
      />
      <path
        d={MARK.flap}
        stroke="var(--accent)"
        pathLength={1}
        className={draw ? 'draw-in [--draw-after:220ms]' : undefined}
      />
    </svg>
  );
}

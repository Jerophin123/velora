/** The folded-V mark. The same drawing is used for apps/desktop-shell/icons/icon.svg. */
export function Logo({ size = 22 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="208 298 608 432"
      fill="none"
      strokeWidth={76}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
    >
      <path d="M248 338 512 690 776 338" stroke="var(--ink)" />
      <path d="M404 338 512 482 620 338" stroke="var(--accent)" />
    </svg>
  );
}

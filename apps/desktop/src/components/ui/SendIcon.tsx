/** Two folded wings and a short trail, drawn in the button's foreground colour. */
export function SendIcon({ size = 18 }: { size?: number }) {
  return (
    <svg
      className="send-plane"
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeLinecap="round"
      strokeLinejoin="round"
      strokeWidth="1.8"
      aria-hidden="true"
      focusable="false"
    >
      <g className="send-trail" strokeWidth="1.6">
        <path d="M2 16.5 5 13.5M4.5 20 8 16.5M9 21.5 11 19.5" />
      </g>
      <g className="send-wings">
        <path
          d="M21.4 2.6 14.6 21 10.8 13.2Z"
          fill="currentColor"
          fillOpacity=".22"
          stroke="none"
        />
        <path d="M20.8 2.5 3.5 8.8a.65.65 0 0 0-.05 1.2l7.35 3.2 3.2 7.35a.65.65 0 0 0 1.2-.05l6.3-17.3a.55.55 0 0 0-.7-.7Z" />
        <path d="M10.8 13.2 17 7" />
      </g>
    </svg>
  );
}

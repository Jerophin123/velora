import { AtSign } from 'lucide-react';
import type { Provider } from '@/types/generated/Provider';

/** The provider's own mark, as people know it from its sign-in pages. Bare, on no plate. */
export function ProviderMark({ provider, size = 20 }: { provider: Provider; size?: number }) {
  switch (provider) {
    case 'google':
      return (
        <svg width={size} height={size} viewBox="0 0 48 48" aria-hidden>
          <path
            fill="#EA4335"
            d="M24 9.5c3.54 0 6.71 1.22 9.21 3.6l6.85-6.85C35.9 2.38 30.47 0 24 0 14.62 0 6.51 5.38 2.56 13.22l7.98 6.19C12.43 13.72 17.74 9.5 24 9.5z"
          />
          <path
            fill="#4285F4"
            d="M46.98 24.55c0-1.57-.15-3.09-.38-4.55H24v9.02h12.94c-.58 2.96-2.26 5.48-4.78 7.18l7.73 6c4.51-4.18 7.09-10.36 7.09-17.65z"
          />
          <path
            fill="#FBBC05"
            d="M10.53 28.59c-.48-1.45-.76-2.99-.76-4.59s.27-3.14.76-4.59l-7.98-6.19C.92 16.46 0 20.12 0 24c0 3.88.92 7.54 2.56 10.78l7.97-6.19z"
          />
          <path
            fill="#34A853"
            d="M24 48c6.48 0 11.93-2.13 15.89-5.81l-7.73-6c-2.15 1.45-4.92 2.3-8.16 2.3-6.26 0-11.57-4.22-13.47-9.91l-7.98 6.19C6.51 42.62 14.62 48 24 48z"
          />
        </svg>
      );
    case 'microsoft':
      return (
        <svg width={size} height={size} viewBox="0 0 21 21" aria-hidden>
          <rect x="1" y="1" width="9" height="9" fill="#F25022" />
          <rect x="11" y="1" width="9" height="9" fill="#7FBA00" />
          <rect x="1" y="11" width="9" height="9" fill="#00A4EF" />
          <rect x="11" y="11" width="9" height="9" fill="#FFB900" />
        </svg>
      );
    case 'yahoo':
      // Yahoo's purple is too dark on the dark theme, so it is lifted there.
      return (
        <svg
          width={size}
          height={size}
          viewBox="0 0 24 24"
          aria-hidden
          className="text-[#6001D2] in-[.on-dark]:text-[#a77bff] [:root[data-theme=dark]_&]:text-[#a77bff]"
        >
          <path fill="currentColor" d="M1.5 5.5h4.2l2.7 6.4 2.8-6.4h4.1l-4.9 10.3V20H7.2v-4.2z" />
          <path fill="currentColor" d="M17.4 5.5h4.1l-1.3 9.3h-2.5z" />
          <circle cx="18.6" cy="18.1" r="1.9" fill="currentColor" />
        </svg>
      );
    case 'fastmail':
      return (
        <svg
          width={size}
          height={size}
          viewBox="0 0 24 24"
          aria-hidden
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinejoin="round"
          className="text-[#0067B9] in-[.on-dark]:text-[#5aa9ec] [:root[data-theme=dark]_&]:text-[#5aa9ec]"
        >
          <path d="M3 5.5h18v13H3zM3 5.5l9 7 9-7" />
        </svg>
      );
    default:
      return <AtSign size={size} strokeWidth={1.75} aria-hidden className="text-ink-soft" />;
  }
}

/** The mark in a fixed space, so names beside it line up. */
export function ProviderTile({ provider }: { provider: Provider }) {
  return (
    <span aria-hidden className="grid size-9 shrink-0 place-items-center">
      <ProviderMark provider={provider} size={24} />
    </span>
  );
}

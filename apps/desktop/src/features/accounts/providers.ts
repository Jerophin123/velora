import type { AccountConfig } from '@/types/generated/AccountConfig';
import type { AuthMethod } from '@/types/generated/AuthMethod';
import type { Protocol } from '@/types/generated/Protocol';
import type { Provider } from '@/types/generated/Provider';
import type { Security } from '@/types/generated/Security';

export const PROVIDERS: readonly { value: Provider; label: string; hint: string }[] = [
  { value: 'google', label: 'Google', hint: 'Gmail and Google Workspace' },
  { value: 'microsoft', label: 'Microsoft', hint: 'Outlook.com and Microsoft 365' },
  { value: 'yahoo', label: 'Yahoo', hint: 'Yahoo Mail' },
  { value: 'fastmail', label: 'Fastmail', hint: 'IMAP or JMAP' },
  { value: 'custom', label: 'Other', hint: 'Any IMAP, POP3 or JMAP server' },
];

export const providerName = (provider: Provider) =>
  PROVIDERS.find(({ value }) => value === provider)?.label ?? 'your provider';

export const PROTOCOLS: readonly { value: Protocol; label: string }[] = [
  { value: 'imap', label: 'IMAP' },
  { value: 'pop3', label: 'POP3' },
  { value: 'jmap', label: 'JMAP' },
];

export const protocolsOf = (provider: Provider) =>
  provider === 'custom'
    ? PROTOCOLS
    : provider === 'fastmail'
      ? PROTOCOLS
      : provider === 'google' || provider === 'yahoo'
        ? PROTOCOLS.filter(({ value }) => value !== 'jmap')
        : [];

/** The ports that servers normally use, from current to old. */
export const USUAL_PORTS: Record<Protocol | 'smtp', Record<Security, number>> = {
  imap: { tls: 993, startTls: 143, none: 143 },
  pop3: { tls: 995, startTls: 110, none: 110 },
  jmap: { tls: 443, startTls: 443, none: 443 },
  smtp: { tls: 465, startTls: 587, none: 25 },
};

/** Whether everything this account sends and receives is encrypted on the way. */
export const isEncrypted = ({ incoming, outgoing }: Pick<AccountConfig, 'incoming' | 'outgoing'>) =>
  incoming.security !== 'none' && outgoing?.security !== 'none';

/** Why a provider cannot be used with this build, when it offers no way to sign in. */
export function noSignInReason(provider: Provider, methods: AuthMethod[]): string | null {
  if (methods.length > 0) return null;
  return `${providerName(provider)} only accepts its own sign-in page for mail apps, and this build of VELORA has not been registered there. The person who builds VELORA can add a registration.`;
}

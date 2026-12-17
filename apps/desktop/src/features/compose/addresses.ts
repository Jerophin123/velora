import type { Address } from '@/types/generated/Address';

/** Only rejects what can never be an address. The core checks properly before sending. */
export const looksValid = (email: string) => /^[^\s@<>]+@[^\s@<>]+$/.test(email);

/** Reads typed or pasted recipients, such as `Ann Lee <ann@example.org>, sam@example.org`. */
export function parseAddresses(input: string): Address[] {
  return (input.match(/(?:"[^"]*"|[^,;\n"])+/g) ?? []).flatMap((part) => {
    const text = part.trim();
    if (!text) return [];
    const match = /^(.*?)\s*<([^<>]+)>$/.exec(text);
    const name = match?.[1]?.replace(/^"(.*)"$/, '$1').trim() ?? '';
    return [{ name, email: (match?.[2] ?? text).trim() }];
  });
}

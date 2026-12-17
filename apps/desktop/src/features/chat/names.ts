import { call } from '@/lib/tauri/bridge';
import type { Draft } from '@/types/generated/Draft';
import type { MessageSummary } from '@/types/generated/MessageSummary';
import { useChat } from './chatStore';

/** A mistake the assistant can correct. The message is written for it. */
export class Problem extends Error {}

const bare = (name: string) => name.trim().replace(/^\[|\]$/g, '');

/** The short name of a message. It keeps the same one for the whole conversation. */
export function nameMessage(message: MessageSummary): string {
  const { messages } = useChat.getState();
  const known = Object.keys(messages).find((name) => messages[name]?.id === message.id);
  const name = known ?? `m${Object.keys(messages).length + 1}`;
  useChat.setState({ messages: { ...messages, [name]: message } });
  return name;
}

export function messageNamed(name: string): MessageSummary {
  const found = useChat.getState().messages[bare(name)];
  if (!found) throw new Problem(`There is no message “${name}”. Find it first.`);
  return found;
}

export const messagesNamed = (names: string[]): MessageSummary[] => [
  ...new Set(names.map(messageNamed)),
];

export function nameDraft(id: string): string {
  const { drafts } = useChat.getState();
  const known = Object.keys(drafts).find((name) => drafts[name] === id);
  if (known) return known;
  const name = `d${Object.keys(drafts).length + 1}`;
  useChat.setState({ drafts: { ...drafts, [name]: id } });
  return name;
}

export async function draftNamed(name: string): Promise<Draft> {
  const id = useChat.getState().drafts[bare(name)];
  if (!id) throw new Problem(`There is no draft “${name}”. List the drafts first.`);
  return call('draft_get', { id });
}

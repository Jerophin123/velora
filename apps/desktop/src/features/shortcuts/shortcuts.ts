import { MOD_LABEL } from '@/constants/platform';
import { useSettings } from '@/features/settings/useSettings';

/** Everything the keyboard can do, with the key it has until the person chooses another. */
export const ACTIONS = {
  palette: ['Do anything', 'Mod+k'],
  compose: ['Write a message', 'c'],
  generate: ['Generate an email', 'g'],
  ask: ['Open or close Ask VELORA', 'q'],
  search: ['Search this list', '/'],
  searchAll: ['Search all mail', 'Mod+f'],
  sync: ['Check for mail', 'F5'],
  settings: ['Settings', 'Mod+,'],
  shortcuts: ['Show shortcuts', '?'],
  focusMode: ['Start or end Focus Mode', 'Mod+Shift+f'],
  home: ['Go to the Command Centre', '1'],
  inbox: ['Go to all inboxes', '2'],
  priority: ['Go to priority mail', '3'],
  followUps: ['Go to follow-ups', '4'],
  next: ['Next message', 'j'],
  previous: ['Previous message', 'k'],
  select: ['Select the open message', 'x'],
  selectAll: ['Select everything in the list', 'Mod+a'],
  archive: ['Archive', 'e'],
  trash: ['Move to trash', 'Delete'],
  junk: ['Mark as spam', '!'],
  star: ['Star', 's'],
  read: ['Mark read or unread', 'u'],
  snooze: ['Snooze', 'b'],
  move: ['Move to a mailbox', 'v'],
  label: ['Change labels', 'l'],
  followUp: ['Remind me about this', 'h'],
  reply: ['Reply', 'r'],
  replyAll: ['Reply to all', 'a'],
  forward: ['Forward', 'f'],
  reading: ['Read without distractions', 'z'],
} as const satisfies Record<string, readonly [string, string]>;

export type ActionName = keyof typeof ACTIONS;
export type Keys = Record<ActionName, string>;
export const ACTION_NAMES = Object.keys(ACTIONS) as ActionName[];

/** An empty string means that the action has no key. */
export const keysWith = (chosen: { [name in string]?: string }): Keys =>
  Object.fromEntries(ACTION_NAMES.map((name) => [name, chosen[name] ?? ACTIONS[name][1]])) as Keys;

export const useKeys = (): Keys => keysWith(useSettings().shortcuts);

type Handler = () => void | false;

/** Handlers by action, as handlers by key. */
export const byKey = (
  keys: Keys,
  handlers: Partial<Record<ActionName, Handler>>,
): Record<string, Handler> =>
  Object.fromEntries(
    Object.entries(handlers)
      .map(([name, handler]) => [keys[name as ActionName], handler] as const)
      .filter(([key]) => key !== ''),
  );

const NAMES: Record<string, string> = {
  Mod: MOD_LABEL,
  Delete: 'Del',
  Escape: 'Esc',
  ' ': 'Space',
  ArrowUp: '↑',
  ArrowDown: '↓',
  ArrowLeft: '←',
  ArrowRight: '→',
};

/** A key as people read it, one entry for each key to hold. */
export const keyParts = (key: string): string[] =>
  key === ''
    ? []
    : key
        .split(/\+(?=.)/)
        .map((part) => NAMES[part] ?? (part.length === 1 ? part.toUpperCase() : part));

export const keyLabel = (key: string) => keyParts(key).join(' ') || undefined;

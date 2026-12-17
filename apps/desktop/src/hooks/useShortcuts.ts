import { useEffect, useEffectEvent } from 'react';

/**
 * Keys are `KeyboardEvent.key` values, with a `Mod+` prefix for Ctrl (or Command on macOS) and
 * `Mod+Shift+` when Shift is held as well. Plain keys are ignored while typing. Return `false` from
 * a handler to leave the key alone.
 */
export type Shortcuts = Record<string, () => void | false>;

const LONE = ['Control', 'Meta', 'Shift', 'Alt', 'AltGraph', 'Dead', 'Tab', 'CapsLock'];

/** The name of the pressed key, or null for keys that cannot be a shortcut on their own. */
export function keyOf(
  event: Pick<KeyboardEvent, 'key' | 'ctrlKey' | 'metaKey' | 'shiftKey'>,
): string | null {
  if (LONE.includes(event.key)) return null;
  if (!event.ctrlKey && !event.metaKey) return event.key;
  const key = event.key.length === 1 ? event.key.toLowerCase() : event.key;
  return `Mod+${event.shiftKey ? 'Shift+' : ''}${key}`;
}

const isTyping = (target: EventTarget | null) =>
  target instanceof HTMLElement &&
  (target.isContentEditable || target.matches('input, textarea, select'));

export function useShortcuts(shortcuts: Shortcuts) {
  const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
    if (event.defaultPrevented || event.altKey || event.isComposing) return;
    // A modal dialog owns the keyboard while it is open.
    if (document.querySelector('dialog[open]')) return;
    if (!event.ctrlKey && !event.metaKey && isTyping(event.target)) return;
    const key = keyOf(event);
    const handler = key === null ? undefined : shortcuts[key];
    if (handler && handler() !== false) event.preventDefault();
  });

  useEffect(() => {
    const listener = (event: KeyboardEvent) => onKeyDown(event);
    window.addEventListener('keydown', listener);
    return () => window.removeEventListener('keydown', listener);
  }, []);
}

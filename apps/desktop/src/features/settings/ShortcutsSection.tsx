import { useState } from 'react';
import { Glyph } from '@/components/ui/Glyph';
import { TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Kbd } from '@/components/ui/Kbd';
import {
  ACTION_NAMES,
  ACTIONS,
  keyParts,
  useKeys,
  type ActionName,
} from '@/features/shortcuts/shortcuts';
import { keyOf } from '@/hooks/useShortcuts';
import { useSettings, useUpdateSettings } from './useSettings';

/** Keys that the window itself, or text fields, need. */
const TAKEN = ['Escape', 'Enter', ' ', 'ArrowUp', 'ArrowDown', 'Home', 'End', 'PageUp', 'PageDown'];
const RESERVED = ['Mod+c', 'Mod+v', 'Mod+x', 'Mod+z', 'Mod+Enter'];

export function ShortcutsSection() {
  const { shortcuts } = useSettings();
  const update = useUpdateSettings();
  const keys = useKeys();
  const [recording, setRecording] = useState<ActionName | null>(null);
  const [problem, setProblem] = useState<string | null>(null);

  const set = (name: ActionName, key: string) => {
    const others = Object.fromEntries(
      Object.entries(shortcuts).filter(([other]) => other !== name),
    );
    update({ shortcuts: key === ACTIONS[name][1] ? others : { ...others, [name]: key } });
    setRecording(null);
    setProblem(null);
  };
  const record = (name: ActionName, event: React.KeyboardEvent) => {
    event.preventDefault();
    event.stopPropagation();
    if (event.key === 'Escape') {
      setRecording(null);
      setProblem(null);
      return;
    }
    const key = keyOf(event.nativeEvent);
    if (key === null) return;
    const user = ACTION_NAMES.find((other) => other !== name && keys[other] === key);
    if (TAKEN.includes(key) || RESERVED.includes(key)) {
      setProblem(`${keyParts(key).join(' ')} is needed elsewhere. Press another key.`);
    } else if (user) {
      setProblem(`${keyParts(key).join(' ')} already means “${ACTIONS[user][0]}”.`);
    } else set(name, key);
  };

  return (
    <>
      <p className="mb-5 text-pretty text-ink-soft">
        Choose “Change” and press the new key. Keys without Ctrl work only while you are not typing.
      </p>
      <ul className="mb-5 divide-y divide-line border-y border-line">
        {ACTION_NAMES.map((name) => (
          <li key={name} aria-label={ACTIONS[name][0]} className="flex items-center gap-3 py-2">
            <span className="mr-auto">
              {ACTIONS[name][0]}
              {recording === name && problem && (
                <span role="alert" className="block text-small text-danger">
                  {problem}
                </span>
              )}
            </span>
            {recording === name ? (
              <button
                type="button"
                autoFocus
                onKeyDown={(event) => record(name, event)}
                onBlur={() => setRecording(null)}
                className="h-8 rounded-control border border-accent px-3 text-small"
              >
                Press a key…
              </button>
            ) : (
              <span className="flex gap-1">
                {keyParts(keys[name]).map((part) => (
                  <Kbd key={part}>{part}</Kbd>
                ))}
                {keys[name] === '' && <span className="text-small text-ink-faint">None</span>}
              </span>
            )}
            {recording !== name && (
              <>
                <TextButton
                  onClick={() => {
                    setProblem(null);
                    setRecording(name);
                  }}
                >
                  Change
                </TextButton>
                {keys[name] !== '' && <TextButton onClick={() => set(name, '')}>Remove</TextButton>}
                {name in shortcuts && (
                  <TextButton onClick={() => set(name, ACTIONS[name][1])}>Reset</TextButton>
                )}
              </>
            )}
          </li>
        ))}
      </ul>
      <Button
        disabled={Object.keys(shortcuts).length === 0}
        onClick={() => update({ shortcuts: {} })}
      >
        <Glyph name="undo" />
        Reset all shortcuts
      </Button>
    </>
  );
}

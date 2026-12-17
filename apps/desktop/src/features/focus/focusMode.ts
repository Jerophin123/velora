import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { useSettings, useUpdateSettings } from '@/features/settings/useSettings';
import { plural, whenTime } from '@/lib/utilities/format';
import { useToasts } from '@/stores/toasts';

/** Focus Mode is a moment in the settings, so it survives a restart and the core knows it too. */
export function useFocusMode() {
  const { focusUntil } = useSettings();
  const update = useUpdateSettings();
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const left = focusUntil - Date.now();
    if (left <= 0) return;
    const timer = window.setTimeout(() => setNow(Date.now()), Math.min(left + 20, 86_400_000));
    return () => window.clearTimeout(timer);
  }, [focusUntil, now]);
  return {
    active: focusUntil > now,
    until: new Date(focusUntil),
    start: (minutes: number) => {
      const until = Date.now() + minutes * 60_000;
      setNow(Date.now());
      update({ focusUntil: until });
      useNavigation.getState().openView({ kind: 'priority' });
      useToasts
        .getState()
        .show(`Focus Mode until ${whenTime(new Date(until))}. Only priority mail is announced.`);
    },
    stop: () => update({ focusUntil: 0 }),
  };
}

export type FocusMode = ReturnType<typeof useFocusMode>;

/** Says when Focus Mode ended by itself. Used once, by the shell. */
export function useFocusEnd({ active, until }: FocusMode) {
  const { focusUntil } = useSettings();
  const before = useRef(active);
  const announce = useEffectEvent(() => {
    if (before.current && !active && focusUntil > 0 && until.getTime() <= Date.now()) {
      useToasts.getState().show('Focus Mode has ended.');
    }
    before.current = active;
  });
  useEffect(() => announce(), [active]);
}

export const minutesLabel = (minutes: number) =>
  minutes % 60 === 0 ? plural(minutes / 60, 'hour') : plural(minutes, 'minute');

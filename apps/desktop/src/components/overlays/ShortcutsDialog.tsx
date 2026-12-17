import { useNavigation } from '@/app/router/navigation';
import { TextButton } from '@/components/ui/Banner';
import { Dialog } from '@/components/ui/Dialog';
import { Kbd } from '@/components/ui/Kbd';
import { ACTION_NAMES, ACTIONS, keyParts, useKeys } from '@/features/shortcuts/shortcuts';

const FIXED: readonly [string, string][] = [
  ['Send the open message', 'Mod+Enter'],
  ['Close or deselect', 'Escape'],
];

export function ShortcutsDialog({ onClose }: { onClose: () => void }) {
  const keys = useKeys();
  const openSettings = useNavigation((state) => state.openSettings);
  const rows = [
    ...ACTION_NAMES.map((name) => [ACTIONS[name][0], keys[name]] as const),
    ...FIXED,
  ].filter(([, key]) => key !== '');
  return (
    <Dialog title="Keyboard shortcuts" wide onClose={onClose}>
      <dl className="grid grid-cols-2 gap-x-8 max-sm:grid-cols-1">
        {rows.map(([action, key]) => (
          <div key={action} className="flex items-center justify-between gap-3 py-1">
            <dt className="text-ink-soft">{action}</dt>
            <dd className="flex shrink-0 gap-1">
              {keyParts(key).map((part) => (
                <Kbd key={part}>{part}</Kbd>
              ))}
            </dd>
          </div>
        ))}
      </dl>
      <p className="mt-4">
        <TextButton
          onClick={() => {
            onClose();
            openSettings('shortcuts');
          }}
        >
          Change shortcuts
        </TextButton>
      </p>
    </Dialog>
  );
}

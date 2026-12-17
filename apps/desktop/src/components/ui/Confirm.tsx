import { useState, type ReactNode } from 'react';
import { Button } from './Button';
import { Dialog } from './Dialog';
import { HoldButton } from './HoldButton';

interface ConfirmProps {
  title: string;
  action: string;
  children: ReactNode;
  /** For what destroys something for good: the button has to be held. */
  hold?: boolean;
  /** The dialog closes once this is done. */
  onConfirm: () => Promise<unknown>;
  onClose: () => void;
}

/** Asks before something that cannot be undone. */
export function Confirm({ title, action, children, hold, onConfirm, onClose }: ConfirmProps) {
  const [busy, setBusy] = useState(false);
  const confirm = () => {
    setBusy(true);
    void onConfirm().finally(onClose);
  };
  return (
    <Dialog title={title} onClose={onClose}>
      <div className="text-pretty text-ink-soft">{children}</div>
      <div className="mt-5 flex items-start justify-end gap-2">
        <Button variant="ghost" autoFocus onClick={onClose}>
          Cancel
        </Button>
        {hold ? (
          <HoldButton disabled={busy} onConfirm={confirm}>
            {action}
          </HoldButton>
        ) : (
          <Button variant="danger" disabled={busy} onClick={confirm}>
            {action}
          </Button>
        )}
      </div>
    </Dialog>
  );
}

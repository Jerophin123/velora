import { WandSparkles } from 'lucide-react';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import { MenuItem } from '@/components/ui/Menu';
import { MenuButton } from '@/components/ui/MenuButton';
import type { RewriteStyle } from '@/types/generated/RewriteStyle';
import { Consent } from './Consent';
import { Origin } from './Origin';
import { useAssistant } from './useAssistant';

const STYLES: readonly { value: RewriteStyle; label: string }[] = [
  { value: 'correct', label: 'Correct mistakes' },
  { value: 'improve', label: 'Make it clearer' },
  { value: 'shorter', label: 'Make it shorter' },
  { value: 'formal', label: 'More formal' },
  { value: 'friendly', label: 'More friendly' },
];

interface RewriteMenuProps {
  draftId: string;
  /** What the person wrote, without the signature and the quote. */
  text: string;
  onUse: (text: string) => void;
}

/** Proposes another wording. The draft changes only when the person takes it. */
export function RewriteMenu({ draftId, text, onUse }: RewriteMenuProps) {
  const assistant = useAssistant();
  const { answer, status } = assistant;
  const close = () => answer.reset();
  return (
    <>
      <MenuButton icon={WandSparkles} label="Rewrite" disabled={!text.trim()}>
        {(dismiss) => (
          <>
            {STYLES.map(({ value, label }) => (
              <MenuItem
                key={value}
                onSelect={() => {
                  dismiss();
                  assistant.ask({ type: 'rewrite', draftId, text, style: value });
                }}
              >
                {label}
              </MenuItem>
            ))}
            {status && (
              <p className="px-2.5 pt-2 pb-1">
                <Origin {...status} />
              </p>
            )}
          </>
        )}
      </MenuButton>
      <Consent assistant={assistant} />
      {answer.status !== 'idle' && (
        <Dialog title="Another wording" wide onClose={close}>
          {answer.isPending && <p role="status">Waiting for an answer…</p>}
          {answer.error && (
            <p role="alert" className="selectable text-danger">
              {answer.error.message}
            </p>
          )}
          {answer.data && (
            <>
              <p className="selectable max-h-[50vh] overflow-y-auto rounded-control bg-hover p-4 text-read wrap-anywhere whitespace-pre-wrap">
                {answer.data.text}
              </p>
              <p className="mt-2">
                <Origin {...answer.data} />
              </p>
            </>
          )}
          <div className="mt-5 flex justify-end gap-2">
            <Button variant="ghost" onClick={close}>
              Keep my text
            </Button>
            {answer.data && (
              <Button
                variant="primary"
                onClick={() => {
                  onUse(answer.data.text);
                  close();
                }}
              >
                Use this text
              </Button>
            )}
          </div>
        </Dialog>
      )}
    </>
  );
}

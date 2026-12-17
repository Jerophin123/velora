import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import type { AssistantTask } from '@/types/generated/AssistantTask';
import type { AssistantState } from './useAssistant';

const SENT: Record<AssistantTask['type'], string> = {
  summarise: 'The text of this conversation, with its names and addresses,',
  actions: 'The text of this conversation, with its names and addresses,',
  reply: 'The text of this conversation, with its names and addresses,',
  rewrite: 'The text you are writing',
  write: 'What you describe, with your name and the recipient,',
  check: 'A test question without any of your mail',
};

/** Asks before any text leaves this computer for the first time. */
export function Consent({ assistant }: { assistant: AssistantState }) {
  const { waiting, status, agree, refuse } = assistant;
  if (!waiting || !status) return null;
  return (
    <Dialog title="Send text to the assistant?" onClose={refuse}>
      <div className="flex flex-col gap-3 text-pretty text-ink-soft">
        <p>
          {SENT[waiting.type]} is sent to{' '}
          <strong className="selectable text-ink wrap-anywhere">{status.origin}</strong>. What
          happens to it there is up to that service.
        </p>
        <p>
          Attachments and encrypted messages are never sent. VELORA sends something only when you
          ask for it. You can withdraw this in Settings, Assistant.
        </p>
      </div>
      <div className="mt-5 flex justify-end gap-2">
        <Button variant="ghost" autoFocus onClick={refuse}>
          Do not send
        </Button>
        <Button variant="primary" onClick={agree}>
          Agree and send
        </Button>
      </div>
    </Dialog>
  );
}

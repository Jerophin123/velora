import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import { ProgressButton } from '@/components/ui/ProgressButton';
import { Segmented } from '@/components/ui/Segmented';
import { TextArea, TextField } from '@/components/ui/TextField';
import { Consent } from '@/features/assistant/Consent';
import { Origin } from '@/features/assistant/Origin';
import { TurnedOff } from '@/features/assistant/TurnedOff';
import { useAssistant } from '@/features/assistant/useAssistant';
import { useCompose } from '@/features/compose/composeStore';
import { toParagraphs } from '@/features/compose/text';
import { useSettings } from '@/features/settings/useSettings';
import { accountsQuery } from '@/lib/api/mail';
import type { WriteTone } from '@/types/generated/WriteTone';

const TONES: readonly { value: WriteTone; label: string }[] = [
  { value: 'neutral', label: 'Neutral' },
  { value: 'formal', label: 'Formal' },
  { value: 'friendly', label: 'Friendly' },
  { value: 'short', label: 'Short' },
];

interface GenerateDialogProps {
  /** Who the email goes to, where the draft already says so. Otherwise the form asks. */
  recipient?: string;
  sender: string;
  /** The draft has text already, which this one takes the place of. */
  replaces?: boolean;
  onUse: (subject: string | null, text: string) => void;
  onClose: () => void;
}

/** Writes an email from what it is for. The result is a proposal until the person takes it. */
export function GenerateDialog(props: GenerateDialogProps) {
  const { recipient, sender, replaces = false, onUse, onClose } = props;
  const { assistant: mode } = useSettings();
  const assistant = useAssistant();
  const { answer, status } = assistant;
  const [purpose, setPurpose] = useState('');
  const [to, setTo] = useState('');
  const [tone, setTone] = useState<WriteTone>('neutral');
  if (mode === 'off') {
    return (
      <Dialog title="Generate an email" onClose={onClose}>
        <TurnedOff onLeave={onClose}>
          VELORA can write an email from a description of what it is for. This needs the assistant,
          which is off.
        </TurnedOff>
      </Dialog>
    );
  }
  return (
    <>
      <Dialog title="Generate an email" wide onClose={onClose}>
        <form
          className="flex flex-col gap-4"
          onSubmit={(event) => {
            event.preventDefault();
            assistant.ask({ type: 'write', purpose, tone, recipient: recipient ?? to, sender });
          }}
        >
          <TextArea
            label="What is the email for?"
            autoFocus
            rows={3}
            placeholder="For example: ask the landlord to repair the heating, and propose Tuesday or Thursday"
            value={purpose}
            onChange={(event) => setPurpose(event.target.value)}
          />
          {recipient === undefined && (
            <TextField
              label="Who is it for?"
              placeholder="A name, or who they are. You choose the address in the draft."
              value={to}
              onChange={(event) => setTo(event.target.value)}
            />
          )}
          <div className="flex flex-wrap items-center justify-between gap-3">
            <Segmented label="Tone" value={tone} options={TONES} onChange={setTone} />
            <ProgressButton type="submit" busy={answer.isPending} disabled={!purpose.trim()}>
              {answer.data ? 'Generate again' : 'Generate'}
            </ProgressButton>
          </div>
        </form>
        {answer.error && (
          <p role="alert" className="selectable mt-4 text-danger">
            {answer.error.message}
          </p>
        )}
        {answer.data && (
          <section aria-label="Proposed email" className="mt-5 rounded-control bg-hover p-4">
            {answer.data.subject && (
              <h3 className="selectable mb-2 font-semibold">{answer.data.subject}</h3>
            )}
            <p className="selectable max-h-[34vh] overflow-y-auto text-read wrap-anywhere whitespace-pre-wrap">
              {answer.data.text}
            </p>
          </section>
        )}
        <footer className="mt-4 flex flex-wrap items-center justify-between gap-3">
          <span className="flex flex-col">
            {status && <Origin {...status} />}
            {answer.data && (
              <span className="text-small text-ink-faint">
                Written by {answer.data.model}. Read it before you send it.
                {replaces && ' It replaces what you have written so far.'}
              </span>
            )}
          </span>
          {answer.data && (
            <Button
              variant="primary"
              onClick={() => {
                onUse(answer.data.subject, answer.data.text);
                onClose();
              }}
            >
              Use this email
            </Button>
          )}
        </footer>
      </Dialog>
      <Consent assistant={assistant} />
    </>
  );
}

/** The same form away from any draft. What it writes opens as a new one. */
export function NewGenerateDialog({ onClose }: { onClose: () => void }) {
  const start = useCompose((state) => state.start);
  const { data: accounts = [] } = useQuery(accountsQuery);
  const identities = accounts.flatMap((info) => info.identities);
  const sender = (identities.find(({ isDefault }) => isDefault) ?? identities[0])?.name ?? '';
  return (
    <GenerateDialog
      sender={sender}
      onUse={(subject, text) =>
        void start('new', undefined, (content) => ({
          subject: subject ?? '',
          html: toParagraphs(text) + content.html,
        }))
      }
      onClose={onClose}
    />
  );
}

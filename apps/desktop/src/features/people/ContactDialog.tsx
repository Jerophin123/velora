import { useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { Button } from '@/components/ui/Button';
import { Confirm } from '@/components/ui/Confirm';
import { Dialog } from '@/components/ui/Dialog';
import { TextArea, TextField } from '@/components/ui/TextField';
import { attempt, messageOf } from '@/lib/api/attempt';
import { refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import type { Contact } from '@/types/generated/Contact';

interface ContactDialogProps {
  contact: Contact;
  /** Whether it is stored already. */
  exists: boolean;
  onClose: () => void;
}

export function ContactDialog({ contact, exists, onClose }: ContactDialogProps) {
  const client = useQueryClient();
  const [name, setName] = useState(contact.name);
  const [emails, setEmails] = useState(contact.emails.join('\n'));
  const [notes, setNotes] = useState(contact.notes);
  const [problem, setProblem] = useState<string | null>(null);
  const [deleting, setDeleting] = useState(false);

  const save = async () => {
    const list = emails.split(/[\s,;]+/).filter(Boolean);
    try {
      await call('contact_save', {
        contact: { ...contact, name: name.trim(), emails: list, notes },
      });
    } catch (error) {
      setProblem(messageOf(error));
      return;
    }
    await refresh(client, 'people');
    onClose();
  };

  return (
    <Dialog title={exists ? 'Edit contact' : 'New contact'} onClose={onClose}>
      <form
        className="flex flex-col gap-3"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <TextField
          label="Name"
          autoFocus
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
        <TextArea
          label="Email addresses, one on each line"
          rows={3}
          spellCheck={false}
          value={emails}
          onChange={(event) => setEmails(event.target.value)}
        />
        <TextArea
          label="Notes"
          rows={3}
          value={notes}
          onChange={(event) => setNotes(event.target.value)}
        />
        {problem && (
          <p role="alert" className="text-danger">
            {problem}
          </p>
        )}
        <div className="mt-2 flex gap-2">
          {exists && (
            <Button variant="danger" className="mr-auto" onClick={() => setDeleting(true)}>
              Delete…
            </Button>
          )}
          <Button variant="ghost" className="ml-auto" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" variant="primary" disabled={!emails.trim()}>
            Save
          </Button>
        </div>
      </form>
      {deleting && (
        <Confirm
          title={`Delete ${contact.name || 'this contact'}?`}
          action="Delete"
          onClose={() => setDeleting(false)}
          onConfirm={async () => {
            if ((await attempt(call('contact_delete', { id: contact.id }))) === undefined) return;
            await refresh(client, 'people');
            onClose();
          }}
        >
          Messages with this person are not affected.
        </Confirm>
      )}
    </Dialog>
  );
}

import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Glyph } from '@/components/ui/Glyph';
import { useState } from 'react';
import { TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Confirm } from '@/components/ui/Confirm';
import { TextField } from '@/components/ui/TextField';
import { NameDialog } from '@/features/inbox/ViewMenu';
import { attempt } from '@/lib/api/attempt';
import { labelsQuery, MAIL, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import type { Label } from '@/types/generated/Label';

export function LabelsSection() {
  const client = useQueryClient();
  const { data: labels = [] } = useQuery(labelsQuery);
  const [name, setName] = useState('');
  const [renaming, setRenaming] = useState<Label | null>(null);
  const [deleting, setDeleting] = useState<Label | null>(null);

  return (
    <>
      <p className="mb-5 text-pretty text-ink-soft">
        A message can have several labels and stays where it is. Many mail servers store them, so
        other apps see them too. With other servers they stay on this computer.
      </p>
      <form
        className="mb-6 flex items-end gap-2"
        onSubmit={(event) => {
          event.preventDefault();
          void attempt(call('label_create', { name: name.trim() })).then(async (label) => {
            if (!label) return;
            setName('');
            await refresh(client, 'labels');
          });
        }}
      >
        <TextField
          label="New label"
          className="flex-1"
          value={name}
          onChange={(event) => setName(event.target.value)}
        />
        <Button type="submit" variant="primary" className="h-9" disabled={!name.trim()}>
          <Glyph name="plus" />
          Create
        </Button>
      </form>
      <ul className="divide-y divide-line border-y border-line empty:hidden">
        {labels.map((label) => (
          <li key={label.id} className="flex items-center gap-4 py-2.5">
            <span className="min-w-0 flex-1 truncate">{label.name}</span>
            <TextButton onClick={() => setRenaming(label)}>Rename</TextButton>
            <TextButton onClick={() => setDeleting(label)}>Delete</TextButton>
          </li>
        ))}
      </ul>
      {renaming && (
        <NameDialog
          title="Rename label"
          action="Rename"
          initial={renaming.name}
          onClose={() => setRenaming(null)}
          onSave={(next) => call('label_rename', { id: renaming.id, name: next })}
        />
      )}
      {deleting && (
        <Confirm
          title={`Delete the label “${deleting.name}”?`}
          action="Delete label"
          onClose={() => setDeleting(null)}
          onConfirm={async () => {
            await attempt(call('label_delete', { id: deleting.id }));
            await refresh(client, ...MAIL);
          }}
        >
          The messages themselves are not deleted.
        </Confirm>
      )}
    </>
  );
}

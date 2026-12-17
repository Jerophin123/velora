import { useQueryClient } from '@tanstack/react-query';
import { Ellipsis } from 'lucide-react';
import { useState } from 'react';
import { INBOX, useNavigation } from '@/app/router/navigation';
import { Button } from '@/components/ui/Button';
import { Confirm } from '@/components/ui/Confirm';
import { Dialog } from '@/components/ui/Dialog';
import { MenuItem, MenuLine } from '@/components/ui/Menu';
import { MenuButton } from '@/components/ui/MenuButton';
import { TextField } from '@/components/ui/TextField';
import { mailboxLabel, viewRole } from '@/features/mail/views';
import { attempt } from '@/lib/api/attempt';
import { MAIL, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { plural } from '@/lib/utilities/format';
import { useToasts } from '@/stores/toasts';
import type { Mailbox } from '@/types/generated/Mailbox';
import type { MailView } from '@/types/generated/MailView';

type Asking = 'rename' | 'delete' | 'empty' | 'create' | null;

/** What can be done with the mailbox that is shown. */
export function ViewMenu({ view, mailboxes }: { view: MailView; mailboxes: Mailbox[] }) {
  const client = useQueryClient();
  const openView = useNavigation((state) => state.openView);
  const [asking, setAsking] = useState<Asking>(null);
  const { show } = useToasts.getState();

  const shown =
    view.kind === 'mailbox'
      ? mailboxes.filter((box) => box.id === view.mailboxId)
      : view.kind === 'unified'
        ? mailboxes.filter((box) => box.role === view.role)
        : [];
  const single = view.kind === 'mailbox' ? shown[0] : undefined;
  const role = viewRole(view, mailboxes);
  const canEmpty = role === 'trash' || role === 'junk';
  if (shown.length === 0) return null;

  const onEach = async (command: 'mailbox_mark_read' | 'mailbox_empty') => {
    let changed = 0;
    for (const box of shown) changed += (await attempt(call(command, { id: box.id }))) ?? 0;
    await refresh(client, ...MAIL);
    return changed;
  };
  const choose = (close: () => void, next: Asking) => () => {
    close();
    setAsking(next);
  };

  return (
    <>
      <MenuButton icon={Ellipsis} label="Mailbox actions" className="-mr-2">
        {(close) => (
          <>
            <MenuItem
              disabled={shown.every((box) => box.unread === 0)}
              onSelect={() => {
                close();
                void onEach('mailbox_mark_read').then((count) =>
                  show(`${plural(count, 'message')} marked as read.`),
                );
              }}
            >
              Mark all as read
            </MenuItem>
            {canEmpty && (
              <MenuItem
                danger
                disabled={shown.every((box) => box.total === 0)}
                onSelect={choose(close, 'empty')}
              >
                {role === 'trash' ? 'Empty trash…' : 'Delete all spam…'}
              </MenuItem>
            )}
            {single && (
              <>
                <MenuLine />
                <MenuItem onSelect={choose(close, 'create')}>New mailbox…</MenuItem>
                {!single.role && (
                  <>
                    <MenuItem onSelect={choose(close, 'rename')}>Rename…</MenuItem>
                    <MenuItem danger onSelect={choose(close, 'delete')}>
                      Delete mailbox…
                    </MenuItem>
                  </>
                )}
              </>
            )}
          </>
        )}
      </MenuButton>
      {asking === 'empty' && (
        <Confirm
          title={role === 'trash' ? 'Empty the trash?' : 'Delete all spam?'}
          action="Delete forever"
          hold
          onClose={() => setAsking(null)}
          onConfirm={async () => {
            const count = await onEach('mailbox_empty');
            show(`${plural(count, 'message')} deleted.`);
          }}
        >
          The messages are also deleted from the server. This cannot be undone.
        </Confirm>
      )}
      {asking === 'delete' && single && (
        <Confirm
          title={`Delete “${mailboxLabel(single)}”?`}
          action="Delete mailbox"
          hold
          onClose={() => setAsking(null)}
          onConfirm={async () => {
            if ((await attempt(call('mailbox_delete', { id: single.id }))) === undefined) return;
            openView(INBOX);
            await refresh(client, ...MAIL);
          }}
        >
          The mailbox and the {plural(single.total, 'message')} in it are deleted from the server.
          This cannot be undone.
        </Confirm>
      )}
      {asking === 'create' && single && (
        <NameDialog
          title="New mailbox"
          action="Create"
          initial=""
          hint="Use / to put it inside another mailbox, such as Work/Invoices."
          onClose={() => setAsking(null)}
          onSave={(name) => call('mailbox_create', { account: single.accountId, name })}
        />
      )}
      {asking === 'rename' && single && (
        <NameDialog
          title="Rename mailbox"
          action="Rename"
          initial={single.path}
          onClose={() => setAsking(null)}
          onSave={(name) => call('mailbox_rename', { id: single.id, name })}
        />
      )}
    </>
  );
}

interface NameDialogProps {
  title: string;
  action: string;
  initial: string;
  hint?: string;
  onSave: (name: string) => Promise<unknown>;
  onClose: () => void;
}

export function NameDialog({ title, action, initial, hint, onSave, onClose }: NameDialogProps) {
  const client = useQueryClient();
  const [name, setName] = useState(initial);
  const [busy, setBusy] = useState(false);
  return (
    <Dialog title={title} onClose={onClose}>
      <form
        onSubmit={(event) => {
          event.preventDefault();
          setBusy(true);
          void attempt(onSave(name.trim())).then(async (result) => {
            setBusy(false);
            if (result === undefined) return;
            await refresh(client, ...MAIL);
            onClose();
          });
        }}
      >
        <TextField
          label="Name"
          autoFocus
          value={name}
          hint={hint}
          onChange={(event) => setName(event.target.value)}
        />
        <div className="mt-5 flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button
            type="submit"
            variant="primary"
            disabled={busy || !name.trim() || name === initial}
          >
            {busy ? 'Please wait…' : action}
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

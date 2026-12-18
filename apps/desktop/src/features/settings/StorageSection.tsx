import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Glyph } from '@/components/ui/Glyph';
import { useState } from 'react';
import { ErrorState } from '@/components/feedback/ErrorState';
import { Button } from '@/components/ui/Button';
import { Confirm } from '@/components/ui/Confirm';
import { attempt, messageOf } from '@/lib/api/attempt';
import { accountsQuery, refresh, storageQuery } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { fileSize, plural, shortTime } from '@/lib/utilities/format';
import { localInput } from '@/lib/utilities/times';
import { useToasts } from '@/stores/toasts';
import { Row, Section } from './Section';

export function StorageSection() {
  const client = useQueryClient();
  const { data, error, refetch } = useQuery(storageQuery);
  const { data: accounts = [] } = useQuery(accountsQuery);
  const { show } = useToasts.getState();
  const [busy, setBusy] = useState<'check' | 'backup' | null>(null);
  const [health, setHealth] = useState<{ ok: boolean; text: string } | null>(null);
  const [restoring, setRestoring] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);

  if (error) {
    return (
      <ErrorState
        title="Storage could not be read"
        message={error.message}
        onRetry={() => void refetch()}
      />
    );
  }
  const nameOfAccount = (id: string) =>
    accounts.find((info) => info.account.id === id)?.account.name ?? 'Removed account';
  const refused = data?.pending.some((change) => change.error !== null);

  return (
    <>
      <Section title="On this computer">
        <dl className="grid grid-cols-[1fr_auto] gap-y-1.5 py-3 [&>dd]:text-right">
          <dt className="text-ink-soft">Messages</dt>
          <dd className="tabular-nums">{data?.messages.toLocaleString() ?? '…'}</dd>
          <dt className="text-ink-soft">Database</dt>
          <dd className="tabular-nums">{data ? fileSize(data.databaseBytes) : '…'}</dd>
          <dt className="text-ink-soft">Downloaded messages and attachments</dt>
          <dd className="tabular-nums">{data ? fileSize(data.filesBytes) : '…'}</dd>
        </dl>
        <Row
          label="Check the database"
          hint={
            health && (
              <span role="status" className={health.ok ? 'text-accent' : 'text-danger'}>
                {health.text}
              </span>
            )
          }
        >
          {() => (
            <Button
              disabled={busy !== null}
              onClick={() => {
                setBusy('check');
                call('integrity_check')
                  .then(
                    (problems) =>
                      setHealth(
                        problems.length === 0
                          ? { ok: true, text: 'No problems found.' }
                          : {
                              ok: false,
                              text: `${plural(problems.length, 'problem')} found. Restore a backup, or remove and add the account again. ${problems.slice(0, 3).join(' ')}`,
                            },
                      ),
                    (cause: unknown) => setHealth({ ok: false, text: messageOf(cause) }),
                  )
                  .finally(() => setBusy(null));
              }}
            >
              <Glyph name="shield" busy={busy === 'check'} />
              {busy === 'check' ? 'Checking…' : 'Check'}
            </Button>
          )}
        </Row>
      </Section>

      <Section title="Changes on their way to the server">
        {data?.pending.length === 0 && <p className="py-3 text-ink-soft">Nothing is waiting.</p>}
        {data?.pending.map((change) => (
          <div key={change.id} className="flex items-baseline gap-4 py-2">
            <div className="min-w-0 flex-1">
              <div className="truncate">{change.description}</div>
              {change.error && (
                <div className="text-small text-danger">
                  The server refused this. VELORA shows its version again. {change.error}
                </div>
              )}
            </div>
            <span className="shrink-0 text-small text-ink-faint">
              {nameOfAccount(change.accountId)}, {shortTime(new Date(change.createdAt), new Date())}
            </span>
          </div>
        ))}
        {refused && (
          <div className="py-3">
            <Button
              onClick={() =>
                void attempt(call('refused_clear')).then(() => refresh(client, 'storage'))
              }
            >
              <Glyph name="trash" />
              Clear refused changes
            </Button>
          </div>
        )}
      </Section>

      <Section title="Backup">
        <Row
          label="Back up everything"
          hint="Mail, drafts, contacts, rules and settings. Passwords and private keys are not included. The copy is not encrypted."
        >
          {() => (
            <Button
              disabled={busy !== null}
              onClick={() => {
                setBusy('backup');
                const name = `VELORA backup ${localInput(new Date()).replace('T', ' ').replace(':', '-')}`;
                void attempt(call('backup_create', { name }))
                  .then((done) => done && show('Backup finished.'))
                  .finally(() => setBusy(null));
              }}
            >
              <Glyph name="download" busy={busy === 'backup'} />
              {busy === 'backup' ? 'Backing up…' : 'Back up…'}
            </Button>
          )}
        </Row>
        <Row label="Restore a backup" hint="VELORA restarts with the content of the backup.">
          {() => (
            <Button onClick={() => setRestoring(true)}>
              <Glyph name="undo" />
              Restore…
            </Button>
          )}
        </Row>
        {problem && (
          <p role="alert" className="py-3 text-danger">
            {problem}
          </p>
        )}
      </Section>

      {restoring && (
        <Confirm
          title="Replace everything with a backup?"
          action="Choose backup…"
          onClose={() => setRestoring(false)}
          onConfirm={() =>
            call('backup_restore').then(
              () => undefined,
              (cause: unknown) => setProblem(messageOf(cause)),
            )
          }
        >
          What is stored now is moved aside, not deleted. Drafts and changes made after the backup
          are only in that older copy. You may have to sign in to your accounts again.
        </Confirm>
      )}
    </>
  );
}

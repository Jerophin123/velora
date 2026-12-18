import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Glyph } from '@/components/ui/Glyph';
import { useState } from 'react';
import { TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Confirm } from '@/components/ui/Confirm';
import { Dialog } from '@/components/ui/Dialog';
import { Select, TextField } from '@/components/ui/TextField';
import { attempt, messageOf } from '@/lib/api/attempt';
import { accountsQuery, keysQuery, refresh, trustedQuery } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { useToasts } from '@/stores/toasts';
import type { KeyInfo } from '@/types/generated/KeyInfo';
import { Section } from './Section';

type Asking = 'create' | 'import' | { remove: KeyInfo } | { exportPrivate: KeyInfo } | null;

export function SecuritySection() {
  const client = useQueryClient();
  const { data: keys = [] } = useQuery(keysQuery);
  const { data: trusted = [] } = useQuery(trustedQuery);
  const [asking, setAsking] = useState<Asking>(null);
  const close = () => setAsking(null);
  const save = async (fingerprint: string, isPrivate: boolean) => {
    const done = await attempt(call('key_export', { fingerprint, private: isPrivate }));
    if (done) useToasts.getState().show('Key saved.');
  };

  return (
    <>
      <Section title="OpenPGP keys">
        <div className="py-3">
          <p className="mb-3 text-pretty text-ink-soft">
            With your own key you can sign messages and read encrypted ones. To encrypt a message,
            you need the public key of everyone it goes to. Compare fingerprints with people over
            another channel before you rely on their keys. The subject, sender and recipients of a
            message are never encrypted.
          </p>
          <div className="flex gap-2">
            <Button variant="primary" onClick={() => setAsking('create')}>
              <Glyph name="key" />
              Create a key
            </Button>
            <Button onClick={() => setAsking('import')}>
              <Glyph name="download" />
              Import a key
            </Button>
          </div>
        </div>
        {keys.map((key) => (
          <div key={key.fingerprint} className="py-3">
            <div className="flex flex-wrap items-baseline gap-x-3">
              <span className="font-medium">{key.name || key.email}</span>
              <span className="text-small text-ink-faint">{key.email}</span>
              <span className="text-small text-accent">
                {key.hasPrivate ? 'Your key' : 'Public key'}
              </span>
              {!key.usable && <span className="text-small text-danger">Expired or revoked</span>}
            </div>
            <div className="selectable mt-1 font-mono text-micro break-all text-ink-soft">
              {key.fingerprint.match(/.{1,4}/g)?.join(' ')}
            </div>
            {key.expiresAt !== null && (
              <div className="text-small text-ink-faint">
                Valid until {new Date(key.expiresAt).toLocaleDateString()}
              </div>
            )}
            <div className="mt-1.5 flex gap-4">
              <TextButton onClick={() => void save(key.fingerprint, false)}>
                Save public key
              </TextButton>
              {key.hasPrivate && (
                <TextButton onClick={() => setAsking({ exportPrivate: key })}>
                  Save private key
                </TextButton>
              )}
              <TextButton onClick={() => setAsking({ remove: key })}>Remove</TextButton>
            </div>
          </div>
        ))}
      </Section>

      <Section title="Remote images">
        <p className="py-3 text-pretty text-ink-soft">
          {trusted.length === 0
            ? 'Images on other servers are blocked in every message until you allow them.'
            : 'Images on other servers are blocked, except in messages from these addresses. Anyone can write a false address into a message.'}
        </p>
        {trusted.map((email) => (
          <div key={email} className="flex items-center justify-between py-2">
            <span className="selectable truncate">{email}</span>
            <TextButton
              onClick={() =>
                void attempt(call('sender_trust', { email, trusted: false })).then(() =>
                  refresh(client, 'trusted', 'message'),
                )
              }
            >
              Block again
            </TextButton>
          </div>
        ))}
      </Section>

      <Section title="What is stored here">
        <p className="py-3 text-pretty text-ink-soft">
          Passwords, sign-in tokens and private keys are kept in your system’s credential store.
          Mail and drafts are stored unencrypted in your user folder, so turn on your system’s disk
          encryption to protect them if this computer is lost.
        </p>
      </Section>

      {asking === 'create' && <CreateKeyDialog onClose={close} />}
      {asking === 'import' && <ImportKeyDialog onClose={close} />}
      {asking !== null && typeof asking === 'object' && 'remove' in asking && (
        <Confirm
          title="Remove this key?"
          action="Remove key"
          hold
          onClose={close}
          onConfirm={async () => {
            await attempt(call('key_delete', { fingerprint: asking.remove.fingerprint }));
            await refresh(client, 'keys', 'message');
          }}
        >
          {asking.remove.hasPrivate
            ? 'Without your private key you can never again read messages that were encrypted for you. Save a copy first, unless you are sure.'
            : `You can no longer encrypt messages to ${asking.remove.email} or check their signatures.`}
        </Confirm>
      )}
      {asking !== null && typeof asking === 'object' && 'exportPrivate' in asking && (
        <Confirm
          title="Save your private key?"
          action="Save private key"
          onClose={close}
          onConfirm={() => save(asking.exportPrivate.fingerprint, true)}
        >
          The file is not protected by a password. Whoever has it can read your encrypted mail and
          sign in your name. Keep it somewhere safe and offline.
        </Confirm>
      )}
    </>
  );
}

function CreateKeyDialog({ onClose }: { onClose: () => void }) {
  const client = useQueryClient();
  const { data: accounts = [] } = useQuery(accountsQuery);
  const identities = accounts.flatMap((info) => info.identities);
  const [identity, setIdentity] = useState(identities[0]?.id ?? '');
  const [busy, setBusy] = useState(false);
  return (
    <Dialog title="Create a key" onClose={onClose}>
      {identities.length === 0 ? (
        <p className="text-ink-soft">Add an account first. A key belongs to an email address.</p>
      ) : (
        <form
          className="flex flex-col gap-4"
          onSubmit={(event) => {
            event.preventDefault();
            setBusy(true);
            void attempt(call('key_generate', { identity })).then(async (done) => {
              setBusy(false);
              if (done === undefined) return;
              await refresh(client, 'keys');
              onClose();
            });
          }}
        >
          <Select
            label="For"
            value={identity}
            options={identities.map((option) => ({ value: option.id, label: option.email }))}
            onChange={setIdentity}
          />
          <div className="flex justify-end gap-2">
            <Button variant="ghost" onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit" variant="primary" disabled={busy}>
              {busy ? 'Creating…' : 'Create'}
            </Button>
          </div>
        </form>
      )}
    </Dialog>
  );
}

function ImportKeyDialog({ onClose }: { onClose: () => void }) {
  const client = useQueryClient();
  const [passphrase, setPassphrase] = useState('');
  const [problem, setProblem] = useState<string | null>(null);
  return (
    <Dialog title="Import a key" onClose={onClose}>
      <form
        className="flex flex-col gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          setProblem(null);
          call('key_import', { passphrase }).then(
            async (done) => {
              if (!done) return;
              await refresh(client, 'keys', 'message');
              useToasts.getState().show('Key imported.');
              onClose();
            },
            (error: unknown) => setProblem(messageOf(error)),
          );
        }}
      >
        <TextField
          label="Passphrase"
          type="password"
          hint="Only for a private key that is protected by one."
          value={passphrase}
          onChange={(event) => setPassphrase(event.target.value)}
        />
        {problem && (
          <p role="alert" className="text-danger">
            {problem}
          </p>
        )}
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" variant="primary">
            Choose file…
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

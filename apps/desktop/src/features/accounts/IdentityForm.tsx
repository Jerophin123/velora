import { useQueryClient } from '@tanstack/react-query';
import { useId, useState } from 'react';
import { Glyph } from '@/components/ui/Glyph';
import { Button } from '@/components/ui/Button';
import { Switch } from '@/components/ui/Switch';
import { TextArea, TextField } from '@/components/ui/TextField';
import { messageOf } from '@/lib/api/attempt';
import { refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import type { Identity } from '@/types/generated/Identity';

interface IdentityFormProps {
  identity: Identity;
  action: string;
  /** Whether making it the default is a choice. The only identity is always the default. */
  canChoose: boolean;
  onSaved: () => void;
  onCancel?: () => void;
}

/** Who messages come from: name, address and signature. */
export function IdentityForm(props: IdentityFormProps) {
  const client = useQueryClient();
  const switchId = useId();
  const [identity, setIdentity] = useState(props.identity);
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState<string | null>(null);
  const change = (part: Partial<Identity>) => setIdentity({ ...identity, ...part });

  const save = async () => {
    setBusy(true);
    setProblem(null);
    try {
      await call('identity_save', { identity });
      await refresh(client, 'accounts');
      props.onSaved();
    } catch (error) {
      setProblem(messageOf(error));
      setBusy(false);
    }
  };
  return (
    <form
      className="flex flex-col gap-4"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <TextField
        label="Your name"
        autoFocus
        hint="People see this name when you write to them."
        value={identity.name}
        onChange={(event) => change({ name: event.target.value })}
      />
      <TextField
        label="Email address"
        type="email"
        value={identity.email}
        onChange={(event) => change({ email: event.target.value.trim() })}
      />
      <TextArea
        label="Signature"
        hint="Added below new messages. Leave it empty for none."
        value={identity.signature}
        onChange={(event) => change({ signature: event.target.value })}
      />
      {props.canChoose && (
        <div className="flex items-center justify-between gap-4">
          <span id={switchId}>Use this identity unless I choose another</span>
          <Switch
            labelledBy={switchId}
            checked={identity.isDefault}
            onChange={(isDefault) => change({ isDefault })}
          />
        </div>
      )}
      {problem && (
        <p role="alert" className="text-danger">
          {problem}
        </p>
      )}
      <div className="flex justify-end gap-2">
        {props.onCancel && (
          <Button variant="ghost" onClick={props.onCancel}>
            Cancel
          </Button>
        )}
        <Button type="submit" variant="primary" disabled={busy || !identity.email}>
          {props.action === 'Continue' && <Glyph name="forward" />}
          {props.action}
        </Button>
      </div>
    </form>
  );
}

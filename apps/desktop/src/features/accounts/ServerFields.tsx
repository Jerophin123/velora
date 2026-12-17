import { ShieldOff } from 'lucide-react';
import type { ReactNode } from 'react';
import { Banner } from '@/components/ui/Banner';
import { Select, TextField } from '@/components/ui/TextField';
import type { AccountConfig } from '@/types/generated/AccountConfig';
import type { Endpoint } from '@/types/generated/Endpoint';
import type { OutgoingSignIn } from '@/types/generated/OutgoingSignIn';
import type { Security } from '@/types/generated/Security';
import { USUAL_PORTS } from './providers';

const SECURITY: readonly { value: Security; label: string }[] = [
  { value: 'tls', label: 'TLS' },
  { value: 'startTls', label: 'STARTTLS' },
  { value: 'none', label: 'None' },
];
const SIGN_IN: readonly { value: OutgoingSignIn; label: string }[] = [
  { value: 'same', label: 'Same as incoming mail' },
  { value: 'own', label: 'Own user name and password' },
  { value: 'none', label: 'No sign-in' },
];
const KINDS = { imap: 'IMAP', pop3: 'POP3', jmap: 'JMAP' } as const;

interface ServerFieldsProps {
  config: AccountConfig;
  onChange: (config: AccountConfig) => void;
  outgoingPassword: string;
  onOutgoingPassword: (password: string) => void;
  /** A password for the outgoing server is already stored. */
  stored?: boolean;
}

/** Everything about the incoming and the outgoing server. */
export function ServerFields(props: ServerFieldsProps) {
  const { config, onChange, outgoingPassword, onOutgoingPassword, stored } = props;
  const { incoming, outgoing, protocol, outgoingSignIn } = config;
  const exposed = [incoming, outgoing].filter((endpoint) => endpoint?.security === 'none');
  return (
    <div className="flex flex-col gap-5">
      <Group title={`Incoming mail (${KINDS[protocol]})`}>
        <EndpointFields
          name={protocol === 'jmap' ? 'JMAP server' : 'Incoming mail server'}
          endpoint={incoming}
          ports={USUAL_PORTS[protocol]}
          onlyTls={protocol === 'jmap'}
          onChange={(endpoint) => onChange({ ...config, incoming: endpoint })}
        />
        <TextField
          label="User name"
          value={config.username}
          onChange={(event) => onChange({ ...config, username: event.target.value })}
        />
      </Group>
      {outgoing && (
        <Group title="Outgoing mail (SMTP)">
          <EndpointFields
            name="Outgoing mail server"
            endpoint={outgoing}
            ports={USUAL_PORTS.smtp}
            onChange={(endpoint) => onChange({ ...config, outgoing: endpoint })}
          />
          <Select
            label="Sign-in for outgoing mail"
            value={outgoingSignIn}
            options={SIGN_IN}
            onChange={(value) =>
              onChange({
                ...config,
                outgoingSignIn: value,
                outgoingUsername: config.outgoingUsername || config.username,
              })
            }
          />
          {outgoingSignIn === 'own' && (
            <div className="grid grid-cols-2 gap-2">
              <TextField
                label="Outgoing user name"
                value={config.outgoingUsername}
                onChange={(event) => onChange({ ...config, outgoingUsername: event.target.value })}
              />
              <TextField
                label="Outgoing password"
                type="password"
                value={outgoingPassword}
                hint={stored ? 'Leave empty to keep the stored one.' : undefined}
                onChange={(event) => onOutgoingPassword(event.target.value)}
              />
            </div>
          )}
        </Group>
      )}
      {exposed.length > 0 && (
        <Banner icon={ShieldOff} tone="danger">
          Without encryption, others on the network can read your password and your mail. Choose
          this only if your server offers nothing else.
        </Banner>
      )}
    </div>
  );
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <fieldset className="flex flex-col gap-3">
      <legend className="mb-2 font-semibold">{title}</legend>
      {children}
    </fieldset>
  );
}

interface EndpointFieldsProps {
  name: string;
  endpoint: Endpoint;
  ports: Record<Security, number>;
  onlyTls?: boolean;
  onChange: (endpoint: Endpoint) => void;
}

function EndpointFields({ name, endpoint, ports, onlyTls, onChange }: EndpointFieldsProps) {
  return (
    <div className="grid grid-cols-[1fr_88px_116px] items-end gap-2">
      <TextField
        label={name}
        value={endpoint.host}
        onChange={(event) => onChange({ ...endpoint, host: event.target.value.trim() })}
      />
      <TextField
        label="Port"
        inputMode="numeric"
        value={endpoint.port || ''}
        onChange={(event) => {
          const port = Number(event.target.value.replace(/\D/g, ''));
          onChange({ ...endpoint, port: Math.min(port, 65_535) });
        }}
      />
      <Select
        label="Security"
        value={endpoint.security}
        options={onlyTls ? SECURITY.slice(0, 1) : SECURITY}
        onChange={(security) => {
          // A port that was typed in by hand stays.
          const usual = !endpoint.port || Object.values(ports).includes(endpoint.port);
          onChange({ ...endpoint, security, port: usual ? ports[security] : endpoint.port });
        }}
      />
    </div>
  );
}

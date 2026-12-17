import { CircleCheck } from 'lucide-react';
import { plural } from '@/lib/utilities/format';
import type { AccountConfig } from '@/types/generated/AccountConfig';
import type { ConnectionResult } from '@/types/generated/ConnectionResult';

interface ConnectionChecksProps {
  config: Pick<AccountConfig, 'protocol' | 'incoming' | 'outgoing'>;
  result: ConnectionResult;
}

/** What a real test of both servers found. */
export function ConnectionChecks({ config, result }: ConnectionChecksProps) {
  const checks = [
    {
      name: config.protocol === 'jmap' ? 'Mail server' : 'Incoming mail',
      host: config.incoming.host,
      detail: [
        `${result.incomingMs} ms`,
        result.mailboxes !== null && plural(result.mailboxes, 'mailbox', 'mailboxes'),
      ],
    },
    ...(config.outgoing && result.outgoingMs !== null
      ? [{ name: 'Outgoing mail', host: config.outgoing.host, detail: [`${result.outgoingMs} ms`] }]
      : []),
  ];
  return (
    <ul aria-label="Connection" className="flex flex-col gap-2">
      {checks.map((check) => (
        <li key={check.name} className="flex items-start gap-3 rounded-control bg-hover p-3">
          <CircleCheck size={18} strokeWidth={1.75} className="text-accent" aria-hidden />
          <div className="min-w-0">
            <div className="font-medium">{check.name} works</div>
            <div className="selectable truncate text-small text-ink-faint">
              {[check.host, ...check.detail].filter(Boolean).join(' · ')}
            </div>
          </div>
        </li>
      ))}
    </ul>
  );
}

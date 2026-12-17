import { useQuery } from '@tanstack/react-query';
import { Activity, RefreshCw } from 'lucide-react';
import { useNavigation } from '@/app/router/navigation';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorState } from '@/components/feedback/ErrorState';
import { Waiting } from '@/components/feedback/Handoff';
import { Page } from '@/components/layout/Page';
import { Button } from '@/components/ui/Button';
import { TimelineRow } from '@/features/timeline/TimelineRow';
import { attempt } from '@/lib/api/attempt';
import { accountsQuery, diagnosticsQuery } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { fullTime } from '@/lib/utilities/format';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import { isEncrypted, PROTOCOLS } from './providers';
import { StatusLine } from './StatusLine';

/** How each connection is doing, as the core knows it. */
export function DiagnosticsScreen() {
  const { data: accounts, error, refetch } = useQuery(accountsQuery);
  return (
    <Page
      title="Account diagnostics"
      intro="The connection of each account, its last problem and the changes that still wait for the server."
    >
      {error && (
        <ErrorState
          title="Accounts could not be read"
          message={error.message}
          onRetry={() => void refetch()}
        />
      )}
      {!accounts && !error && <Waiting tall />}
      {accounts?.length === 0 && <EmptyState icon={Activity} title="No account connected" />}
      {accounts?.map((info) => (
        <Connection key={info.account.id} info={info} />
      ))}
    </Page>
  );
}

const time = (ms: number | null | undefined, otherwise: string) =>
  ms ? fullTime(new Date(ms)) : otherwise;

function Connection({ info }: { info: AccountInfo }) {
  const openSettings = useNavigation((state) => state.openSettings);
  const { account, status } = info;
  const { data, error } = useQuery(diagnosticsQuery(account.id));
  const protocol = PROTOCOLS.find(({ value }) => value === account.protocol)?.label;
  const facts: [string, string][] = data
    ? [
        ['Incoming', `${protocol} · ${account.incoming.host}:${account.incoming.port}`],
        [
          'Outgoing',
          account.outgoing
            ? `SMTP · ${account.outgoing.host}:${account.outgoing.port}`
            : 'Through the incoming server',
        ],
        [
          'Encryption',
          isEncrypted(account) ? 'TLS with a verified certificate' : 'Not fully encrypted',
        ],
        ['Connected since', time(data.connectedAt, 'Not connected')],
        ['Last finished check', time(data.lastSyncAt, 'None yet')],
        [
          'New mail',
          data.pushes ? 'The server reports it at once' : 'VELORA asks every few minutes',
        ],
        ['Failed attempts since the last success', String(data.failures)],
      ]
    : [];
  return (
    <section aria-label={account.name} className="mb-10">
      <header className="flex flex-wrap items-center gap-x-4 gap-y-2 border-b border-line-strong pb-2.5">
        <div className="min-w-[200px] flex-1">
          <h2 className="truncate font-semibold">{account.name}</h2>
          <div role="status">
            <StatusLine info={info} />
          </div>
        </div>
        {status.state === 'needsAuth' && (
          <Button variant="primary" onClick={() => openSettings('accounts')}>
            Sign in
          </Button>
        )}
        <Button onClick={() => void attempt(call('sync_now', { account: account.id }))}>
          <RefreshCw size={14} strokeWidth={1.75} aria-hidden />
          Check now
        </Button>
      </header>
      {error && (
        <p role="alert" className="py-3 text-danger">
          {error.message}
        </p>
      )}
      <dl className="selectable grid grid-cols-[minmax(160px,auto)_1fr] gap-x-6 gap-y-1.5 py-4 max-sm:grid-cols-1">
        {facts.map(([label, value]) => (
          <div key={label} className="contents">
            <dt className="text-ink-faint">{label}</dt>
            <dd className="text-pretty">{value}</dd>
          </div>
        ))}
        {data?.lastError && (
          <>
            <dt className="text-ink-faint">Last problem</dt>
            <dd className="text-pretty">
              {data.lastError}
              <span className="block text-small text-ink-faint">{time(data.lastErrorAt, '')}</span>
            </dd>
          </>
        )}
      </dl>
      {data && data.changes.length > 0 && (
        <details className="mb-3" open>
          <summary className="w-fit rounded-control font-medium">
            Waiting for the server ({data.changes.length})
          </summary>
          <ul className="mt-1 text-small">
            {data.changes.map((change) => (
              <li key={change.id} className="py-1">
                {change.description}
                {change.error && <span className="block text-danger">{change.error}</span>}
              </li>
            ))}
          </ul>
        </details>
      )}
      {data && data.capabilities.length > 0 && (
        <details className="mb-3">
          <summary className="w-fit rounded-control font-medium">
            What the server can do ({data.capabilities.length})
          </summary>
          <p className="selectable mt-1 font-mono text-small wrap-anywhere text-ink-soft">
            {data.capabilities.join(' ')}
          </p>
        </details>
      )}
      {data && data.activity.length > 0 && (
        <details>
          <summary className="w-fit rounded-control font-medium">
            History ({data.activity.length})
          </summary>
          <ol className="mt-1">
            {data.activity.map((activity) => (
              <TimelineRow
                key={activity.id}
                withDay
                accounts={[]}
                entry={{
                  key: String(activity.id),
                  at: activity.at,
                  kind: 'sync',
                  accountId: activity.accountId,
                  title: '',
                  detail: activity.detail,
                  messageId: null,
                  draftId: null,
                  activity: activity.kind,
                }}
              />
            ))}
          </ol>
        </details>
      )}
    </section>
  );
}

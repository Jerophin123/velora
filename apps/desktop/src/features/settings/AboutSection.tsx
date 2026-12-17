import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { Button } from '@/components/ui/Button';
import { messageOf } from '@/lib/api/attempt';
import { systemStatusQuery } from '@/lib/api/systemStatus';
import { call } from '@/lib/tauri/bridge';
import { LegalLinks } from '@/features/legal/LegalText';
import { Row, Section } from './Section';

export function AboutSection() {
  const { data } = useQuery(systemStatusQuery);
  if (data?.core.state !== 'ready') return null;
  const facts = [
    ['Version', data.appVersion],
    ['Platform', `${data.os} ${data.arch}`],
    ['Database schema', String(data.core.schemaVersion)],
    ['SQLite', data.core.sqliteVersion],
  ] as const;
  return (
    <>
      <Section title="VELORA">
        <dl className="selectable py-2 font-mono text-small">
          {facts.map(([name, value]) => (
            <div key={name} className="flex justify-between py-1">
              <dt className="text-ink-faint">{name}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      </Section>
      <Section title="Updates">
        {data.updates ? (
          <UpdateRow />
        ) : (
          <p className="py-3 text-pretty text-ink-soft">
            This build does not update itself. Install a newer version over it to update.
          </p>
        )}
      </Section>
      <Section title="Legal">
        <p className="flex flex-col gap-2 py-3">
          <span className="text-ink-soft">
            Copyright © 2026 the VELORA authors. All rights reserved.
          </span>
          <LegalLinks />
        </p>
      </Section>
    </>
  );
}

type Update =
  | { state: 'unknown' | 'looking' | 'none' | 'installing' }
  | { state: 'found'; version: string }
  | { state: 'failed'; message: string };

function UpdateRow() {
  const [update, setUpdate] = useState<Update>({ state: 'unknown' });
  const failed = (error: unknown) => setUpdate({ state: 'failed', message: messageOf(error) });
  const look = () => {
    setUpdate({ state: 'looking' });
    call('update_check').then(
      (version) => setUpdate(version ? { state: 'found', version } : { state: 'none' }),
      failed,
    );
  };
  const note = {
    unknown: 'VELORA only looks when you ask.',
    looking: 'Looking…',
    none: 'You have the latest version.',
    installing: 'Downloading and checking the signature. VELORA then restarts.',
    found: update.state === 'found' ? `Version ${update.version} is available.` : '',
    failed: update.state === 'failed' ? update.message : '',
  }[update.state];
  return (
    <Row label="New versions" hint={<span role="status">{note}</span>}>
      {() =>
        update.state === 'found' ? (
          <Button
            variant="primary"
            onClick={() => {
              setUpdate({ state: 'installing' });
              call('update_install').catch(failed);
            }}
          >
            Install and restart
          </Button>
        ) : (
          <Button
            disabled={update.state === 'looking' || update.state === 'installing'}
            onClick={look}
          >
            Look for updates
          </Button>
        )
      }
    </Row>
  );
}

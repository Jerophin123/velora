import { useQuery } from '@tanstack/react-query';
import { systemStatusQuery } from '@/lib/api/systemStatus';
import { LegalLinks } from '@/features/legal/LegalText';
import { UpdatesSection } from '@/features/updates/UpdatesSection';
import { Section } from './Section';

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
      <UpdatesSection updates={data.updates} />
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

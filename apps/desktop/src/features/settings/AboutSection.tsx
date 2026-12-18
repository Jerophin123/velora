import { useQuery } from '@tanstack/react-query';
import { systemStatusQuery } from '@/lib/api/systemStatus';
import { LegalLinks } from '@/features/legal/LegalText';
import { UpdatesSection } from '@/features/updates/UpdatesSection';
import { RELEASES } from '@/features/whatsNew/releases';
import { Button } from '@/components/ui/Button';
import { Glyph } from '@/components/ui/Glyph';
import { Row, Section } from './Section';
import { useUpdateSettings } from './useSettings';

export function AboutSection() {
  const { data } = useQuery(systemStatusQuery);
  const update = useUpdateSettings();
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
      <Section title="Getting around">
        <Row label="Tour of VELORA" hint="Points out the buttons you will use most.">
          {() => (
            <Button onClick={() => update({ tourPending: true })}>
              <Glyph name="compass" />
              Show the tour
            </Button>
          )}
        </Row>
        {RELEASES[data.appVersion] && (
          <Row label={`What is new in ${data.appVersion}`}>
            {() => (
              <Button onClick={() => update({ seenVersion: '' })}>
                <Glyph name="sparkles" />
                Show what is new
              </Button>
            )}
          </Row>
        )}
      </Section>
      <Section title="Legal">
        <p className="flex flex-col gap-2 py-3">
          <span className="text-ink-soft">
            Copyright © 2026 the VELORA authors. Licensed under the Apache License, Version 2.0.
          </span>
          <LegalLinks />
        </p>
      </Section>
    </>
  );
}

import { useQuery } from '@tanstack/react-query';
import { Glyph } from '@/components/ui/Glyph';
import { TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Switch } from '@/components/ui/Switch';
import { Row, Section } from '@/features/settings/Section';
import { useSettings, useUpdateSettings } from '@/features/settings/useSettings';
import { attempt } from '@/lib/api/attempt';
import { call } from '@/lib/tauri/bridge';
import type { Updates } from '@/types/generated/Updates';
import { newsOf } from './UpdateNotice';
import { RELEASES, updateQuery, useInstalling } from './useUpdates';

export function UpdatesSection({ updates }: { updates: Updates }) {
  return (
    <Section title="Updates">
      {updates === 'here' ? (
        <Here />
      ) : (
        <Row
          label="New versions"
          hint={
            updates === 'system'
              ? 'VELORA was installed as a package, so new versions come with the updates of your system.'
              : 'This copy was not installed from a package and does not update itself.'
          }
        >
          {() => (
            <Button onClick={() => void attempt(call('link_open', { url: RELEASES }))}>
              <Glyph name="external" />
              Show all versions
            </Button>
          )}
        </Row>
      )}
    </Section>
  );
}

function Here() {
  const { lookForUpdates } = useSettings();
  const change = useUpdateSettings();
  const { running, error, install } = useInstalling();
  // Looks when asked, and shows what the daily look has found.
  const look = useQuery({ ...updateQuery, enabled: false });
  const version = look.data;
  const note = () => {
    if (running) return 'Downloading and checking the signature. VELORA then restarts.';
    if (look.isFetching) return 'Looking…';
    if (error) return error;
    if (look.error) return look.error.message;
    if (version) return `Version ${version} is available.`;
    return look.isSuccess ? 'You have the latest version.' : 'VELORA has not looked yet.';
  };
  return (
    <>
      <Row label="New versions" hint={<span role="status">{note()}</span>}>
        {() => (
          <span className="flex shrink-0 items-center gap-3">
            {version && (
              <TextButton onClick={() => void attempt(call('link_open', { url: newsOf(version) }))}>
                <span className="inline-flex items-center gap-1">
                  What is new
                  <Glyph name="external" size={13} />
                </span>
              </TextButton>
            )}
            {version ? (
              <Button variant="primary" disabled={running} onClick={() => void install()}>
                <Glyph name="download" busy={running} />
                Update and restart
              </Button>
            ) : (
              <Button disabled={look.isFetching} onClick={() => void look.refetch()}>
                <Glyph name="refresh" busy={look.isFetching} />
                Look for updates
              </Button>
            )}
          </span>
        )}
      </Row>
      <Row
        label="Look for updates every day"
        hint="VELORA only tells you about them. The server sees your IP address, and nothing about your mail."
      >
        {(id) => (
          <Switch
            labelledBy={id}
            checked={lookForUpdates}
            onChange={(lookForUpdates) => change({ lookForUpdates })}
          />
        )}
      </Row>
    </>
  );
}

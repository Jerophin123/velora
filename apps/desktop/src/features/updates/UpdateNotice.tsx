import { Download } from 'lucide-react';
import { useNavigation } from '@/app/router/navigation';
import { TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Glyph } from '@/components/ui/Glyph';
import { IconButton } from '@/components/ui/IconButton';
import { attempt } from '@/lib/api/attempt';
import { call } from '@/lib/tauri/bridge';
import { RELEASES, useAvailableUpdate, useInstalling } from './useUpdates';

/** Offers a new version in the sidebar. Nothing is installed before someone asks for it. */
export function UpdateNotice({ rail }: { rail: boolean }) {
  const version = useAvailableUpdate();
  const { running, error, install } = useInstalling();
  const openSettings = useNavigation((state) => state.openSettings);
  if (!version) return null;
  if (rail) {
    return (
      <IconButton
        icon={Download}
        label={`Update to ${version}`}
        tooltipSide="right"
        className="mb-2 text-accent!"
        onClick={() => openSettings('about')}
      />
    );
  }
  return (
    <section
      aria-label="Update"
      className="mb-2.5 flex shrink-0 flex-col gap-2 rounded-box bg-accent-soft p-3"
    >
      <div className="flex flex-wrap items-baseline justify-between gap-x-2">
        <p className="font-medium">VELORA {version}</p>
        <TextButton onClick={() => void attempt(call('link_open', { url: newsOf(version) }))}>
          <span className="inline-flex items-center gap-1">
            What is new
            <Glyph name="external" size={13} />
          </span>
        </TextButton>
      </div>
      <Button variant="primary" className="shine" disabled={running} onClick={() => void install()}>
        <Glyph name="download" busy={running} />
        {running ? 'Downloading…' : 'Update and restart'}
      </Button>
      {error && (
        <p role="alert" className="text-small text-pretty text-danger">
          {error}
        </p>
      )}
    </section>
  );
}

export const newsOf = (version: string) => `${RELEASES}/tag/v${version}`;

import { lazy, Suspense } from 'react';
import { useQuery } from '@tanstack/react-query';
import { systemStatusQuery } from '@/lib/api/systemStatus';
import { unseenRelease } from '@/features/whatsNew/releases';
import { Bootstrap } from '@/app/bootstrap/Bootstrap';
import { useCoreEvents } from '@/app/useCoreEvents';
import { AppProviders } from '@/app/providers/AppProviders';
import { AppShell } from '@/components/layout/AppShell';
import { Toaster } from '@/components/feedback/Toaster';
import { useSettings, useUpdateSettings } from '@/features/settings/useSettings';
import { SetupFlow } from '@/features/setup/SetupFlow';

// Each is seen once at most, so neither is loaded at every start.
const Tour = lazy(() => import('@/features/tour/Tour').then((m) => ({ default: m.Tour })));
const WhatsNew = lazy(() =>
  import('@/features/whatsNew/WhatsNew').then((m) => ({ default: m.WhatsNew })),
);

export function App() {
  return (
    <AppProviders>
      <Bootstrap>
        <Main />
        <Toaster />
      </Bootstrap>
    </AppProviders>
  );
}

function Main() {
  const { setupStep, seenVersion, tourPending } = useSettings();
  const update = useUpdateSettings();
  const { data: status } = useQuery(systemStatusQuery);
  // The setup shows the state of connections as well.
  useCoreEvents();
  if (setupStep !== 'done') return <SetupFlow step={setupStep} />;
  const version = status?.appVersion;
  const release = unseenRelease(version, seenVersion);
  if (version && release) {
    return (
      <Suspense>
        <WhatsNew
          version={version}
          release={release}
          onDone={(tour) => update({ seenVersion: version, ...(tour && { tourPending: true }) })}
        />
      </Suspense>
    );
  }
  return (
    <>
      <AppShell />
      {tourPending && (
        <Suspense>
          <Tour onEnd={() => update({ tourPending: false })} />
        </Suspense>
      )}
    </>
  );
}

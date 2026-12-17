import { Bootstrap } from '@/app/bootstrap/Bootstrap';
import { useCoreEvents } from '@/app/useCoreEvents';
import { AppProviders } from '@/app/providers/AppProviders';
import { AppShell } from '@/components/layout/AppShell';
import { Toaster } from '@/components/feedback/Toaster';
import { useSettings } from '@/features/settings/useSettings';
import { SetupFlow } from '@/features/setup/SetupFlow';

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
  const { setupStep } = useSettings();
  // The setup shows the state of connections as well.
  useCoreEvents();
  return setupStep === 'done' ? <AppShell /> : <SetupFlow step={setupStep} />;
}

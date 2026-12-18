import { useQuery } from '@tanstack/react-query';
import { useEffect, type ReactNode } from 'react';
import { ErrorState } from '@/components/feedback/ErrorState';
import { useSettingsEvents, useSettingsQuery } from '@/features/settings/useSettings';
import { useMediaQuery } from '@/hooks/useMediaQuery';
import { systemStatusQuery } from '@/lib/api/systemStatus';
import type { AppSettings } from '@/types/generated/AppSettings';
import { dismissSplash } from './splash';

/** Waits for the Rust core and its settings before showing the application. */
export function Bootstrap({ children }: { children: ReactNode }) {
  const status = useQuery(systemStatusQuery);
  const coreReady = status.data?.core.state === 'ready';
  const settings = useSettingsQuery(coreReady);
  useSettingsEvents();

  const ready =
    Boolean(settings.data) ||
    status.data?.core.state === 'failed' ||
    Boolean(status.error ?? settings.error);
  useEffect(() => {
    if (ready) dismissSplash();
  }, [ready]);

  if (status.data?.core.state === 'failed') {
    return <Failure message={status.data.core.message} />;
  }
  const error = status.error ?? settings.error;
  if (error) {
    const retry = () => void (status.error ? status.refetch() : settings.refetch());
    return <Failure message={error.message} onRetry={retry} />;
  }
  // Local reads finish within a few frames, so a spinner would only flicker.
  if (!settings.data) return null;
  return <Appearance settings={settings.data}>{children}</Appearance>;
}

function Failure({ message, onRetry }: { message: string; onRetry?: () => void }) {
  const dark = useMediaQuery('(prefers-color-scheme: dark)');
  useTheme(dark ? 'dark' : 'light');
  return (
    <main className="grid h-full place-items-center p-8">
      <ErrorState title="VELORA could not start" message={message} onRetry={onRetry} />
    </main>
  );
}

function Appearance({ settings, children }: { settings: AppSettings; children: ReactNode }) {
  const systemDark = useMediaQuery('(prefers-color-scheme: dark)');
  useTheme(settings.theme === 'system' ? (systemDark ? 'dark' : 'light') : settings.theme);

  useEffect(() => {
    document.documentElement.toggleAttribute('data-reduce-motion', settings.reduceMotion);
  }, [settings.reduceMotion]);

  // Animations are CSS, which global.css stills for "reduce motion".
  return children;
}

function useTheme(theme: 'light' | 'dark') {
  useEffect(() => {
    document.documentElement.dataset['theme'] = theme;
    // For the start screen of the next launch, see public/theme.js.
    try {
      localStorage.setItem('velora-theme', theme);
    } catch {
      // The system's preference then decides.
    }
  }, [theme]);
}

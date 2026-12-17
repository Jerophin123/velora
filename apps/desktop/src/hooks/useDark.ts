import { useSettings } from '@/features/settings/useSettings';
import { useMediaQuery } from './useMediaQuery';

/** Whether VELORA is dark now, by choice or following the system. */
export function useDark(): boolean {
  const { theme } = useSettings();
  const system = useMediaQuery('(prefers-color-scheme: dark)');
  return theme === 'system' ? system : theme === 'dark';
}

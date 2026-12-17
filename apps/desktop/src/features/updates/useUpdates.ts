import { queryOptions, useQuery } from '@tanstack/react-query';
import { create } from 'zustand';
import { useCompose } from '@/features/compose/composeStore';
import { useSettings } from '@/features/settings/useSettings';
import { messageOf } from '@/lib/api/attempt';
import { systemStatusQuery } from '@/lib/api/systemStatus';
import { call } from '@/lib/tauri/bridge';

const HOUR = 3_600_000;

export const RELEASES = 'https://github.com/Jerophin123/velora/releases';

/** The newer version, or null. */
export const updateQuery = queryOptions({
  queryKey: ['update'],
  queryFn: () => call('update_check'),
  gcTime: Infinity,
});

/** Looks once a day while that is switched on, and sooner again if it did not work. */
export function useAvailableUpdate(): string | null {
  const { data: status } = useQuery(systemStatusQuery);
  const { lookForUpdates } = useSettings();
  const { data } = useQuery({
    ...updateQuery,
    enabled: status?.updates === 'here' && lookForUpdates,
    refetchInterval: (query) => (query.state.status === 'error' ? HOUR : 24 * HOUR),
    refetchIntervalInBackground: true,
  });
  return data ?? null;
}

interface Installing {
  running: boolean;
  error: string | null;
  install: () => Promise<void>;
}

export const useInstalling = create<Installing>((set, get) => ({
  running: false,
  error: null,
  install: async () => {
    if (get().running) return;
    set({ running: true, error: null });
    try {
      // VELORA ends without asking again, so what is being written has to be stored.
      await useCompose.getState().putAside();
      if (useCompose.getState().activeId) throw new Error('Save your message first.');
      // Ends VELORA if it works.
      await call('update_install');
    } catch (error) {
      set({ error: messageOf(error) });
    }
    set({ running: false });
  },
}));

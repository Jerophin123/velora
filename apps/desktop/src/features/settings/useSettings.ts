import {
  queryOptions,
  useMutation,
  useQuery,
  useQueryClient,
  useSuspenseQuery,
} from '@tanstack/react-query';
import { useCallback, useEffect } from 'react';
import { call, subscribe } from '@/lib/tauri/bridge';
import { appSettingsSchema } from '@/lib/validation/settings';
import { useToasts } from '@/stores/toasts';
import type { AppSettings } from '@/types/generated/AppSettings';
import type { SettingsPatch } from '@/types/generated/SettingsPatch';

const settingsQuery = queryOptions({
  queryKey: ['settings'],
  queryFn: async () => appSettingsSchema.parse(await call('settings_get')),
});

export const useSettingsQuery = (enabled: boolean) => useQuery({ ...settingsQuery, enabled });

/** Current settings. Only use below Bootstrap, which has already loaded them. */
export const useSettings = (): AppSettings => useSuspenseQuery(settingsQuery).data;

/** Applies a change at once, stores it in Rust, and reverts with a message if that fails. */
export function useUpdateSettings() {
  const client = useQueryClient();
  const { mutate } = useMutation({
    mutationFn: (patch: SettingsPatch) => call('settings_update', { patch }),
    // Run in order, so an older answer never overwrites a newer choice.
    scope: { id: 'settings' },
    onMutate: (patch) => {
      client.setQueryData(settingsQuery.queryKey, (old) => old && { ...old, ...patch });
    },
    onError: async (error) => {
      useToasts.getState().show(error.message, { tone: 'danger' });
      await client.invalidateQueries({ queryKey: settingsQuery.queryKey });
    },
  });
  return useCallback((patch: SettingsPatch) => mutate(patch), [mutate]);
}

export function useResetSettings() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => call('settings_reset'),
    scope: { id: 'settings' },
    onSuccess: (settings) => {
      client.setQueryData(settingsQuery.queryKey, settings);
      useToasts.getState().show('Settings restored to their defaults.');
    },
    onError: (error) => useToasts.getState().show(error.message, { tone: 'danger' }),
  });
}

/** Keeps the cache in step with changes announced by Rust, such as from another window. */
export function useSettingsEvents() {
  const client = useQueryClient();
  useEffect(() => {
    const subscription = subscribe('settings:updated', ({ settings }) => {
      // While a change of our own is queued the cache is ahead of this event.
      if (client.isMutating() > 0) return;
      const parsed = appSettingsSchema.safeParse(settings);
      if (parsed.success) client.setQueryData(settingsQuery.queryKey, parsed.data);
    });
    subscription.catch((error: unknown) => console.error('No settings events', error));
    return () => void subscription.then((unlisten) => unlisten()).catch(() => undefined);
  }, [client]);
}

import { queryOptions } from '@tanstack/react-query';
import { call } from '@/lib/tauri/bridge';

export const systemStatusQuery = queryOptions({
  queryKey: ['system-status'],
  queryFn: () => call('system_status'),
});

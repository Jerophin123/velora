import type { QueryClient } from '@tanstack/react-query';
import { attempt } from '@/lib/api/attempt';
import { refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { whenTime } from '@/lib/utilities/format';
import { useToasts } from '@/stores/toasts';
import { useCompose } from './composeStore';

/**
 * Hands a stored draft over for sending, at once or at a moment. It can be taken back until it
 * leaves. Rejects when the core does not accept it.
 */
export async function sendDraft(
  client: QueryClient,
  id: string,
  at: number | null,
  undoSeconds: number,
) {
  const sendAt = at ?? (undoSeconds > 0 ? Date.now() + undoSeconds * 1000 : null);
  await call('draft_send', { id, sendAt });
  const { forget, openDraft, below } = useCompose.getState();
  forget(id);
  await refresh(client, 'drafts');
  const undo = async () => {
    const back = await attempt(call('draft_unsend', { id }));
    await refresh(client, 'drafts');
    if (back) openDraft(id, below);
  };
  useToasts
    .getState()
    .show(at ? `Will be sent ${whenTime(new Date(at))}, if VELORA is running.` : 'Sending…', {
      duration: at ? 6000 : Math.max(undoSeconds * 1000 - 500, 2500),
      ...(sendAt && { action: { label: 'Undo', run: () => void undo() } }),
    });
}

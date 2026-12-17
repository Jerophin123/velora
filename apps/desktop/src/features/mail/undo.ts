import type { QueryClient } from '@tanstack/react-query';
import { attempt } from '@/lib/api/attempt';
import { MAIL, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import type { ActionResult } from '@/types/generated/ActionResult';

/** Puts messages back to where they were before an action. */
export async function moveBack(client: QueryClient, { undo }: ActionResult) {
  for (const { ids, mailboxId } of undo) {
    const action = { type: 'move', mailboxId } as const;
    await attempt(call('messages_act', { ids, action, from: null }));
  }
  await refresh(client, ...MAIL);
}

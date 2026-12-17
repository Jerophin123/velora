import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { useState } from 'react';
import { useUpdateSettings } from '@/features/settings/useSettings';
import { assistantQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import type { AssistantTask } from '@/types/generated/AssistantTask';

/**
 * Asks the assistant, after the person agreed to the address that text goes to. Nothing is sent
 * without a click, and an answer changes nothing by itself.
 */
export function useAssistant() {
  const client = useQueryClient();
  const updateSettings = useUpdateSettings();
  const { data: status } = useQuery(assistantQuery);
  const [waiting, setWaiting] = useState<AssistantTask | null>(null);
  const answer = useMutation({
    mutationFn: async ({ task, consent }: { task: AssistantTask; consent?: string }) => {
      if (consent) {
        await call('settings_update', { patch: { assistantConsent: consent } });
        updateSettings({ assistantConsent: consent });
        await refresh(client, 'assistant');
      }
      return call('assistant_ask', { task });
    },
  });
  return {
    status,
    answer,
    /** Set while the person is asked whether the text may be sent. */
    waiting,
    ask: (task: AssistantTask) => {
      if (status?.needsConsent) setWaiting(task);
      else answer.mutate({ task });
    },
    agree: () => {
      if (!waiting || !status) return;
      setWaiting(null);
      answer.mutate({ task: waiting, consent: status.origin });
    },
    refuse: () => setWaiting(null),
  };
}

export type AssistantState = ReturnType<typeof useAssistant>;

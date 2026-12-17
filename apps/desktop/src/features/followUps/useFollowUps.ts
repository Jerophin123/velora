import { useQuery, useQueryClient } from '@tanstack/react-query';
import { useSettings } from '@/features/settings/useSettings';
import { attempt } from '@/lib/api/attempt';
import { FOLLOW_UPS, followUpsQuery, refresh, suggestionsQuery } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { daysAgo, plural, shortTime, whenTime } from '@/lib/utilities/format';
import { useToasts } from '@/stores/toasts';
import type { FollowUp } from '@/types/generated/FollowUp';
import type { FollowUpSuggestion } from '@/types/generated/FollowUpSuggestion';

/** Reminders about answers, and what can be done with them. */
export function useFollowUps() {
  const client = useQueryClient();
  const { followUpSuggestions } = useSettings();
  const list = useQuery(followUpsQuery);
  const { data: suggestions = [] } = useQuery({
    ...suggestionsQuery,
    enabled: followUpSuggestions,
  });
  const { show } = useToasts.getState();
  const run = async (work: Promise<unknown>) => {
    const done = (await attempt(work)) !== undefined;
    await refresh(client, ...FOLLOW_UPS);
    return done;
  };
  return {
    list,
    open: list.data?.open ?? [],
    resolved: list.data?.resolved ?? [],
    suggestions: followUpSuggestions ? suggestions : [],
    resolve: async ({ id }: FollowUp) => {
      if (!(await run(call('follow_up_resolve', { id, done: true })))) return;
      const undo = () => void run(call('follow_up_resolve', { id, done: false }));
      show('Marked as done.', { action: { label: 'Undo', run: undo } });
    },
    reopen: ({ id }: FollowUp) => run(call('follow_up_resolve', { id, done: false })),
    reschedule: async ({ id }: FollowUp, dueAt: number) => {
      if (await run(call('follow_up_reschedule', { id, dueAt }))) {
        show(`You will be reminded ${whenTime(new Date(dueAt))}.`);
      }
    },
    note: ({ messageId, kind, dueAt }: FollowUp, note: string) =>
      run(call('follow_up_set', { message: messageId, kind, dueAt, note })),
    remove: ({ id }: FollowUp) => run(call('follow_up_delete', { id })),
    dismiss: ({ message, kind }: FollowUpSuggestion) =>
      run(call('follow_up_dismiss', { message: message.id, kind })),
  };
}

export type FollowUpActions = ReturnType<typeof useFollowUps>;

/** When a reminder is due, seen from now. */
export function dueLabel(dueAt: number, now: number): { text: string; overdue: boolean } {
  const due = new Date(dueAt);
  if (dueAt <= now) {
    const days = daysAgo(due, new Date(now));
    return { text: days === 0 ? 'Due now' : `${plural(days, 'day')} overdue`, overdue: true };
  }
  const days = -daysAgo(due, new Date(now));
  if (days === 0) return { text: `Today ${shortTime(due, new Date(now))}`, overdue: false };
  return { text: days === 1 ? 'Tomorrow' : whenTime(due), overdue: false };
}

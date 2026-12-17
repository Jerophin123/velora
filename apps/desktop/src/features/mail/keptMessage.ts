import { create } from 'zustand';
import type { MessageSummary } from '@/types/generated/MessageSummary';

/** The row of the message that was opened last, for lists that it would otherwise drop out of. */
export const useKept = create<{ message: MessageSummary | null }>(() => ({ message: null }));

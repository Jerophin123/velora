import {
  AlarmClock,
  CalendarClock,
  Inbox,
  KeyRound,
  RefreshCw,
  Reply,
  Send,
  Workflow,
  type LucideIcon,
} from 'lucide-react';
import type { TimelineKind } from '@/types/generated/TimelineKind';

export const KINDS: readonly { value: TimelineKind; label: string; icon: LucideIcon }[] = [
  { value: 'received', label: 'Received', icon: Inbox },
  { value: 'sent', label: 'Sent', icon: Send },
  { value: 'replied', label: 'Replies', icon: Reply },
  { value: 'scheduled', label: 'Scheduled', icon: CalendarClock },
  { value: 'followUp', label: 'Follow-ups', icon: AlarmClock },
  { value: 'rule', label: 'Rules', icon: Workflow },
  { value: 'account', label: 'Accounts', icon: KeyRound },
  { value: 'sync', label: 'Synchronisation', icon: RefreshCw },
];

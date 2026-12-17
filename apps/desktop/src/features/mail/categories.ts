import {
  Bell,
  Briefcase,
  Circle,
  Newspaper,
  OctagonAlert,
  Plane,
  ReceiptText,
  UserRound,
  type LucideIcon,
} from 'lucide-react';
import type { Category } from '@/types/generated/Category';

export const CATEGORIES: readonly { value: Category; label: string; icon: LucideIcon }[] = [
  { value: 'people', label: 'People', icon: UserRound },
  { value: 'work', label: 'Work', icon: Briefcase },
  { value: 'notifications', label: 'Notifications', icon: Bell },
  { value: 'newsletters', label: 'Newsletters', icon: Newspaper },
  { value: 'transactions', label: 'Transactions', icon: ReceiptText },
  { value: 'travel', label: 'Travel', icon: Plane },
  { value: 'other', label: 'Other', icon: Circle },
  { value: 'spam', label: 'Spam', icon: OctagonAlert },
];

export const categoryLabel = (category: Category) =>
  CATEGORIES.find(({ value }) => value === category)?.label ?? 'Other';

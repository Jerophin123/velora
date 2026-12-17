import type { HomeSection } from '@/types/generated/HomeSection';

export const SECTION_TITLES: Record<HomeSection, string> = {
  priority: 'Important and unread',
  needsReply: 'Waiting for you',
  followUps: 'Waiting for others',
  recent: 'Recent messages',
  scheduled: 'Scheduled',
  snoozed: 'Snoozed',
  drafts: 'Drafts',
  accounts: 'Accounts',
  activity: 'Recent activity',
  traffic: 'Received and sent',
  categories: 'Kinds of mail',
  senders: 'Who writes most',
};

export const ALL_SECTIONS = Object.keys(SECTION_TITLES) as HomeSection[];

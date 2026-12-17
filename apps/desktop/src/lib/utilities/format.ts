import type { Address } from '@/types/generated/Address';

const DAY = 86_400_000;

const startOfDay = (date: Date) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();

/** Whole calendar days between two dates, unaffected by daylight-saving changes. */
export function daysAgo(date: Date, now: Date): number {
  return Math.round((startOfDay(now) - startOfDay(date)) / DAY);
}

export function dayGroup(date: Date, now: Date): string {
  const days = daysAgo(date, now);
  if (days <= 0) return 'Today';
  if (days === 1) return 'Yesterday';
  return days < 7 ? 'This week' : 'Earlier';
}

/** Compact timestamp for the message list: time today, weekday this week, otherwise the date. */
export function shortTime(date: Date, now: Date, locale?: string): string {
  const days = daysAgo(date, now);
  if (days === 0) return date.toLocaleTimeString(locale, { hour: 'numeric', minute: '2-digit' });
  if (days > 0 && days < 7) return date.toLocaleDateString(locale, { weekday: 'short' });
  const year = date.getFullYear() === now.getFullYear() ? undefined : 'numeric';
  return date.toLocaleDateString(locale, { day: 'numeric', month: 'short', year });
}

export function fullTime(date: Date, locale?: string): string {
  return date.toLocaleString(locale, { dateStyle: 'full', timeStyle: 'short' });
}

/** A moment in the future, such as when a snoozed message returns. */
export function whenTime(date: Date, locale?: string): string {
  return date.toLocaleString(locale, {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
    hour: 'numeric',
    minute: '2-digit',
  });
}

export function fileSize(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  const units = ['kB', 'MB', 'GB'];
  let value = bytes / 1000;
  let unit = 0;
  while (value >= 999.5 && unit < units.length - 1) {
    value /= 1000;
    unit += 1;
  }
  return `${value < 10 ? value.toFixed(1) : Math.round(value)} ${units[unit]}`;
}

export const plural = (count: number, one: string, many = `${one}s`) =>
  `${count.toLocaleString()} ${count === 1 ? one : many}`;

export const nameOf = (person: Address) => person.name || person.email || 'Unknown sender';

export const people = (list: Address[]) => list.map(nameOf).join(', ');

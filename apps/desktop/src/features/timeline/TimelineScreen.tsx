import { useInfiniteQuery, useQuery } from '@tanstack/react-query';
import { History, Search } from 'lucide-react';
import { useDeferredValue, useState } from 'react';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorState } from '@/components/feedback/ErrorState';
import { Waiting } from '@/components/feedback/Handoff';
import { Page } from '@/components/layout/Page';
import { Button } from '@/components/ui/Button';
import { SearchInput } from '@/components/ui/SearchInput';
import { Select } from '@/components/ui/TextField';
import { accountsQuery, timelineQuery } from '@/lib/api/mail';
import { parseDay } from '@/lib/utilities/search';
import type { TimelineEntry } from '@/types/generated/TimelineEntry';
import type { TimelineKind } from '@/types/generated/TimelineKind';
import { TimelineRow } from './TimelineRow';
import { KINDS } from './kinds';

const PERIODS = [
  { value: '', label: 'All time' },
  { value: 'today', label: 'Today' },
  { value: 'yesterday', label: 'Since yesterday' },
  { value: '7d', label: 'Last 7 days' },
  { value: '1m', label: 'Last month' },
] as const;

/** What really happened, newest first: mail, reminders and what the accounts did. */
export function TimelineScreen() {
  const { data: accounts = [] } = useQuery(accountsQuery);
  const [kinds, setKinds] = useState<TimelineKind[]>([]);
  const [accountId, setAccountId] = useState('');
  const [typed, setTyped] = useState('');
  const [period, setPeriod] = useState<(typeof PERIODS)[number]['value']>('');
  const [now] = useState(() => new Date());
  const person = useDeferredValue(typed.trim());
  const { data, error, refetch, hasNextPage, fetchNextPage, isFetchingNextPage } = useInfiniteQuery(
    timelineQuery(
      {
        kinds,
        accountId: accountId || null,
        person,
        since: period ? parseDay(period, now) : null,
      },
      60,
    ),
  );
  const entries = data?.pages.flat() ?? [];
  const toggle = (kind: TimelineKind) =>
    setKinds(kinds.includes(kind) ? kinds.filter((other) => other !== kind) : [...kinds, kind]);

  return (
    <Page title="Timeline" intro="What happened in your mail and accounts, from stored records.">
      <div className="mb-4 flex flex-wrap items-center gap-1.5" role="group" aria-label="Show">
        {KINDS.map(({ value, label }) => (
          <button
            key={value}
            type="button"
            aria-pressed={kinds.includes(value)}
            onClick={() => toggle(value)}
            className="h-7 rounded-full border border-line-strong px-2.5 text-small text-ink-soft transition duration-150 hover:bg-hover hover:text-ink aria-pressed:border-accent aria-pressed:bg-accent aria-pressed:text-accent-ink"
          >
            {label}
          </button>
        ))}
      </div>
      <div className="mb-6 flex flex-wrap gap-3">
        <SearchInput
          icon={Search}
          label="Name or address"
          value={typed}
          onChange={setTyped}
          className="min-w-[180px] flex-1"
        />
        <Select
          bare
          label="Period"
          className="w-40"
          value={period}
          options={PERIODS}
          onChange={setPeriod}
        />
        {accounts.length > 1 && (
          <Select
            bare
            label="Account"
            className="w-44"
            value={accountId}
            options={[
              { value: '', label: 'All accounts' },
              ...accounts.map(({ account }) => ({ value: account.id, label: account.name })),
            ]}
            onChange={setAccountId}
          />
        )}
      </div>
      {error ? (
        <ErrorState
          title="The timeline could not be read"
          message={error.message}
          onRetry={() => void refetch()}
        />
      ) : !data ? (
        <Waiting rows={8} tall />
      ) : entries.length === 0 ? (
        <EmptyState icon={History} title="Nothing here yet" />
      ) : (
        byDay(entries).map(({ day, entries }) => (
          <section key={day} className="mb-7">
            <h2 className="mb-1 border-b border-line-strong pb-2 font-semibold">{day}</h2>
            <ol>
              {entries.map((entry) => (
                <TimelineRow key={entry.key} entry={entry} accounts={accounts} />
              ))}
            </ol>
          </section>
        ))
      )}
      {hasNextPage && (
        <Button disabled={isFetchingNextPage} onClick={() => void fetchNextPage()}>
          Show earlier
        </Button>
      )}
    </Page>
  );
}

function byDay(entries: TimelineEntry[]): { day: string; entries: TimelineEntry[] }[] {
  const days: { day: string; entries: TimelineEntry[] }[] = [];
  for (const entry of entries) {
    const day = new Date(entry.at).toLocaleDateString(undefined, { dateStyle: 'full' });
    if (days.at(-1)?.day === day) days.at(-1)!.entries.push(entry);
    else days.push({ day, entries: [entry] });
  }
  return days;
}

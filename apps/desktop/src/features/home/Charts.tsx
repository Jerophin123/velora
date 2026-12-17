import { useQuery } from '@tanstack/react-query';
import { useState, type ReactNode } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { TextButton } from '@/components/ui/Banner';
import { Segmented } from '@/components/ui/Segmented';
import { CATEGORIES } from '@/features/mail/categories';
import { useNow } from '@/hooks/useNow';
import { statisticsQuery } from '@/lib/api/mail';
import { nameOf } from '@/lib/utilities/format';
import { DAYS, dayStarts, scaleTop } from './days';
import { Part } from './Part';

const SPANS = [
  { value: '14', label: '14 days' },
  { value: '30', label: '30 days' },
] as const;
const SERIES = [
  { key: 'received', label: 'Received', color: 'bg-chart-in' },
  { key: 'sent', label: 'Sent', color: 'bg-chart-out' },
] as const;
const LAST = `In the last ${DAYS} days`;

function useStatistics() {
  const starts = dayStarts(new Date(useNow()));
  return { starts, ...useQuery(statisticsQuery(starts)) };
}

/** Messages received and sent on each day, as pairs of columns or as a table. */
export function Traffic() {
  const { starts, data, error } = useStatistics();
  const [span, setSpan] = useState<'14' | '30'>('14');
  const [table, setTable] = useState(false);
  const [shown, setShown] = useState<number | null>(null);
  const days = starts
    .slice(0, -1)
    .map((start, index) => ({
      date: new Date(start),
      received: data?.received[index] ?? 0,
      sent: data?.sent[index] ?? 0,
    }))
    .slice(-Number(span));
  const total = (key: 'received' | 'sent') => days.reduce((sum, day) => sum + day[key], 0);
  const top = scaleTop(Math.max(...days.map((day) => Math.max(day.received, day.sent))));
  const long = (date: Date) =>
    date.toLocaleDateString(undefined, { weekday: 'short', day: 'numeric', month: 'short' });
  const every = Math.ceil(days.length / 5);
  const picked = shown === null ? undefined : days[shown];
  return (
    <Part
      section="traffic"
      figure
      empty={error ? error.message : null}
      pending={!data}
      aside={
        <>
          <TextButton onClick={() => setTable(!table)}>
            {table ? 'Show as a chart' : 'Show as a table'}
          </TextButton>
          <Segmented label="Period" value={span} options={SPANS} onChange={setSpan} />
        </>
      }
    >
      <ul aria-label="Totals" className="mb-3 flex gap-5 text-small text-ink-soft">
        {SERIES.map(({ key, label, color }) => (
          <li key={key} className="flex items-center gap-1.5">
            <span aria-hidden className={`size-2.5 rounded-[3px] ${color}`} />
            {label}
            <span className="font-semibold text-ink">{total(key).toLocaleString()}</span>
          </li>
        ))}
      </ul>
      {table ? (
        <div className="max-h-[208px] overflow-y-auto">
          <table className="w-full tabular-nums">
            <thead className="sticky top-0 bg-sheet text-left text-small text-ink-faint">
              <tr>
                <th className="py-1 font-medium">Day</th>
                <th className="py-1 text-right font-medium">Received</th>
                <th className="py-1 text-right font-medium">Sent</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-line">
              {days.toReversed().map((day) => (
                <tr key={day.date.getTime()}>
                  <td className="py-1">{long(day.date)}</td>
                  <td className="py-1 text-right">{day.received.toLocaleString()}</td>
                  <td className="py-1 text-right">{day.sent.toLocaleString()}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      ) : (
        <div
          role="img"
          aria-label={`Messages per day. ${total('received')} received and ${total('sent')} sent in ${span} days. The table has every day.`}
          className="relative flex gap-2 pb-6"
          onPointerLeave={() => setShown(null)}
        >
          <div className="flex h-[160px] w-7 shrink-0 flex-col justify-between text-right text-micro text-ink-faint tabular-nums">
            {[top, top / 2, 0].map((value) => (
              <span key={value} className="-my-2">
                {value.toLocaleString()}
              </span>
            ))}
          </div>
          <div className="relative h-[160px] flex-1">
            {['top-0', 'top-1/2', 'bottom-0'].map((place) => (
              <span key={place} className={`absolute inset-x-0 ${place} border-t border-line`} />
            ))}
            <div className="absolute inset-0 flex">
              {days.map((day, index) => (
                <div
                  key={day.date.getTime()}
                  onPointerEnter={() => setShown(index)}
                  className={`relative flex min-w-0 flex-1 items-end justify-center gap-[2px] rounded-t-[4px] px-px ${index === shown ? 'bg-hover' : ''}`}
                >
                  {SERIES.map(({ key, color }) => (
                    <span
                      key={key}
                      className={`max-w-[12px] flex-1 rounded-t-[4px] ${color}`}
                      style={{ height: `${(day[key] / top) * 100}%` }}
                    />
                  ))}
                  {(days.length - 1 - index) % every === 0 && (
                    <span className="absolute top-full left-1/2 mt-1.5 -translate-x-1/2 text-micro whitespace-nowrap text-ink-faint">
                      {index === days.length - 1
                        ? 'Today'
                        : day.date.toLocaleDateString(undefined, {
                            day: 'numeric',
                            month: 'short',
                          })}
                    </span>
                  )}
                </div>
              ))}
            </div>
            {picked && shown !== null && (
              <div
                className={`pointer-events-none absolute top-0 z-10 rounded-control bg-raised px-3 py-2 text-small whitespace-nowrap shadow-float ${shown < days.length / 2 ? 'translate-x-2' : '-translate-x-[calc(100%+8px)]'}`}
                style={{
                  left: `${((shown + (shown < days.length / 2 ? 1 : 0)) / days.length) * 100}%`,
                }}
              >
                <p className="mb-1 text-ink-faint">{long(picked.date)}</p>
                {SERIES.map(({ key, label, color }) => (
                  <p key={key} className="flex items-center gap-1.5">
                    <span aria-hidden className={`size-2 rounded-[2px] ${color}`} />
                    <span className="font-semibold">{picked[key].toLocaleString()}</span>
                    <span className="text-ink-soft">{label.toLowerCase()}</span>
                  </p>
                ))}
              </div>
            )}
          </div>
        </div>
      )}
    </Part>
  );
}

interface BarProps {
  icon?: ReactNode;
  label: string;
  hint?: string;
  count: number;
  largest: number;
  onClick: () => void;
}

/** A name, a bar and its number. */
function Bar({ icon, label, hint, count, largest, onClick }: BarProps) {
  return (
    <li>
      <button
        type="button"
        title={hint}
        onClick={onClick}
        className="-mx-2 grid w-[calc(100%+16px)] grid-cols-[minmax(0,2fr)_minmax(0,3fr)] items-center gap-3 rounded-control px-2 py-1.5 text-left transition duration-100 hover:bg-hover"
      >
        <span className="flex min-w-0 items-center gap-2">
          {icon}
          <span className="truncate">{label}</span>
        </span>
        <span className="flex items-center gap-2">
          <span
            aria-hidden
            className="h-2.5 rounded-r-[4px] bg-chart-in"
            // Leaves room for the number, which stands at the end of the bar.
            style={{ width: `calc((100% - 48px) * ${count / largest})`, minWidth: 2 }}
          />
          <span className="text-small text-ink-soft tabular-nums">{count.toLocaleString()}</span>
        </span>
      </button>
    </li>
  );
}

export function Categories() {
  const openView = useNavigation((state) => state.openView);
  const { data, error } = useStatistics();
  const counts = data?.categories ?? [];
  const largest = counts[0]?.count ?? 1;
  return (
    <Part
      section="categories"
      pending={!data}
      empty={
        error
          ? error.message
          : data && counts.length === 0
            ? `Nothing arrived ${LAST.toLowerCase()}.`
            : null
      }
      aside={<span className="text-small text-ink-faint">{LAST}</span>}
    >
      {counts.map(({ category, count }) => {
        const { icon: Icon, label } = CATEGORIES.find(({ value }) => value === category)!;
        return (
          <Bar
            key={category}
            icon={
              <Icon size={15} strokeWidth={1.75} className="shrink-0 text-ink-faint" aria-hidden />
            }
            label={label}
            count={count}
            largest={largest}
            onClick={() => openView({ kind: 'category', category })}
          />
        );
      })}
    </Part>
  );
}

export function Senders() {
  const openPerson = useNavigation((state) => state.openPerson);
  const { data, error } = useStatistics();
  const senders = data?.senders ?? [];
  const largest = senders[0]?.count ?? 1;
  return (
    <Part
      section="senders"
      pending={!data}
      empty={
        error
          ? error.message
          : data && senders.length === 0
            ? `Nobody wrote ${LAST.toLowerCase()}.`
            : null
      }
      aside={<span className="text-small text-ink-faint">{LAST}</span>}
    >
      {senders.map(({ sender, count }) => (
        <Bar
          key={sender.email}
          label={nameOf(sender)}
          hint={sender.email}
          count={count}
          largest={largest}
          onClick={() => openPerson(sender.email)}
        />
      ))}
    </Part>
  );
}

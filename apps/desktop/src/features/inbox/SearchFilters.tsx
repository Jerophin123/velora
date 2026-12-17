import { useQuery } from '@tanstack/react-query';
import { useState } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { TextButton } from '@/components/ui/Banner';
import { Select, TextField } from '@/components/ui/TextField';
import { CATEGORIES } from '@/features/mail/categories';
import { accountsQuery, labelsQuery } from '@/lib/api/mail';
import { buildSearch, NO_FIELDS, parseSearch, type SearchFields } from '@/lib/utilities/search';

const MARKS = [
  ['unread', 'Unread'],
  ['starred', 'Starred'],
  ['priority', 'Priority'],
  ['attachment', 'With files'],
] as const;

const TIMES = [
  ['today', 'Today'],
  ['yesterday', 'Since yesterday'],
  ['7d', 'Last 7 days'],
  ['1m', 'Last month'],
  ['1y', 'Last year'],
] as const;

/** Writes the search for the person. What is typed above and what is chosen here are the same. */
export function SearchFilters() {
  const { query, setQuery, setSearching } = useNavigation();
  const { data: accounts = [] } = useQuery(accountsQuery);
  const { data: labels = [] } = useQuery(labelsQuery);
  const [fields, setFields] = useState<SearchFields>(() => parseSearch(query));
  const [written, setWritten] = useState(query);
  // Typed into the search field itself.
  if (query !== written) {
    setWritten(query);
    setFields(parseSearch(query));
  }
  const change = (part: Partial<SearchFields>) => {
    const next = { ...fields, ...part };
    const text = buildSearch(next);
    setFields(next);
    setWritten(text);
    setQuery(text);
  };
  const text = (name: 'from' | 'to' | 'subject' | 'filename', label: string) => (
    <TextField
      label={label}
      value={fields[name]}
      onChange={(event) => change({ [name]: event.target.value })}
    />
  );
  const isDay = /^\d/.test(fields.after) && fields.after.includes('-');

  return (
    <form
      aria-label="Search filters"
      onSubmit={(event) => {
        event.preventDefault();
        setSearching(false);
      }}
      className="mt-3 flex max-h-[45vh] flex-col gap-3 overflow-y-auto rounded-control bg-hover p-3"
    >
      <div className="flex justify-between items-center">
        <span className="font-medium">Search filters</span>
        <TextButton onClick={() => setSearching(false)}>Done</TextButton>
      </div>
      <div className="flex flex-wrap gap-1.5">
        {MARKS.map(([name, label]) => (
          <Toggle key={name} on={fields[name]} onClick={() => change({ [name]: !fields[name] })}>
            {label}
          </Toggle>
        ))}
        {TIMES.map(([value, label]) => (
          <Toggle
            key={value}
            on={fields.after === value}
            onClick={() => change({ after: fields.after === value ? '' : value })}
          >
            {label}
          </Toggle>
        ))}
      </div>
      <div className="grid grid-cols-2 gap-x-3 gap-y-2">
        {text('from', 'From')}
        {text('to', 'To')}
        {text('subject', 'Subject')}
        {text('filename', 'File name')}
        <TextField
          label="From this day"
          type="date"
          value={isDay ? fields.after : ''}
          onChange={(event) => change({ after: event.target.value })}
        />
        <TextField
          label="Before this day"
          type="date"
          value={fields.before}
          onChange={(event) => change({ before: event.target.value })}
        />
        <Select
          label="Account"
          value={fields.account}
          options={[
            { value: '', label: 'Any' },
            ...accounts.map(({ account }) => ({ value: account.email, label: account.name })),
          ]}
          onChange={(account) => change({ account })}
        />
        <Select
          label="Kind"
          value={fields.category}
          options={[{ value: '', label: 'Any' }, ...CATEGORIES]}
          onChange={(category) => change({ category })}
        />
        {labels.length > 0 && (
          <Select
            label="Label"
            value={fields.label}
            options={[
              { value: '', label: 'Any' },
              ...labels.map(({ name }) => ({ value: name, label: name })),
            ]}
            onChange={(label) => change({ label })}
          />
        )}
        <Select
          label="Size"
          value={fields.larger}
          options={[
            { value: '', label: 'Any' },
            { value: '1mb', label: 'Over 1 MB' },
            { value: '5mb', label: 'Over 5 MB' },
            { value: '20mb', label: 'Over 20 MB' },
          ]}
          onChange={(larger) => change({ larger })}
        />
      </div>
      <div className="flex items-center justify-between gap-3 text-small text-ink-faint">
        <span>Everything here can also be typed, such as from:sam or on:yesterday.</span>
        <TextButton onClick={() => change(NO_FIELDS)}>Clear</TextButton>
      </div>
    </form>
  );
}

function Toggle(props: { on: boolean; onClick: () => void; children: string }) {
  return (
    <button
      type="button"
      aria-pressed={props.on}
      onClick={props.onClick}
      className="h-7 rounded-full border border-line-strong px-2.5 text-small text-ink-soft transition duration-150 hover:bg-hover hover:text-ink aria-pressed:border-accent aria-pressed:bg-accent aria-pressed:text-accent-ink"
    >
      {props.children}
    </button>
  );
}

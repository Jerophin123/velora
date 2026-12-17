import { useQuery } from '@tanstack/react-query';
import { clsx } from 'clsx';
import { X } from 'lucide-react';
import { useDeferredValue, useId, useState } from 'react';
import { call } from '@/lib/tauri/bridge';
import { nameOf } from '@/lib/utilities/format';
import type { Address } from '@/types/generated/Address';
import { looksValid, parseAddresses } from './addresses';

interface RecipientFieldProps {
  label: string;
  value: Address[];
  autoFocus?: boolean;
  onChange: (value: Address[]) => void;
}

export function RecipientField({ label, value, autoFocus, onChange }: RecipientFieldProps) {
  const id = useId();
  const [typed, setTyped] = useState('');
  const [chosen, setChosen] = useState(0);
  const [closed, setClosed] = useState(false);
  const search = useDeferredValue(typed.trim());
  const { data = [] } = useQuery({
    queryKey: ['people', 'suggestions', search],
    queryFn: () => call('addresses_suggest', { typed: search }),
    enabled: search.length > 0,
    gcTime: 10_000,
  });
  const known = new Set(value.map((person) => person.email.toLowerCase()));
  const suggestions =
    closed || !search ? [] : data.filter((person) => !known.has(person.email.toLowerCase()));

  const add = (people: Address[]) => {
    const fresh = people.filter((person) => !known.has(person.email.toLowerCase()));
    if (fresh.length > 0) onChange([...value, ...fresh]);
    setTyped('');
    setChosen(0);
  };
  const addTyped = () => {
    if (typed.trim()) add(parseAddresses(typed));
  };

  return (
    <div className="relative mx-5 flex items-start border-b border-line focus-within:border-accent">
      <label htmlFor={id} className="w-16 shrink-0 pt-2 text-ink-faint">
        {label}
      </label>
      <div className="flex max-h-24 min-w-0 flex-1 flex-wrap items-center gap-1 overflow-y-auto py-1">
        {value.map((person) => {
          const valid = looksValid(person.email);
          return (
            <span
              key={person.email}
              title={person.email}
              className={clsx(
                'flex h-6 max-w-full items-center gap-1 rounded-full pr-0.5 pl-2.5 text-small',
                valid ? 'bg-accent-soft' : 'border border-danger text-danger',
              )}
            >
              <span className="truncate">{nameOf(person)}</span>
              {!valid && <span className="sr-only">(not an email address)</span>}
              <button
                type="button"
                aria-label={`Remove ${nameOf(person)}`}
                onClick={() => onChange(value.filter((other) => other !== person))}
                className="grid size-5 shrink-0 place-items-center rounded-full hover:bg-hover"
              >
                <X size={12} aria-hidden />
              </button>
            </span>
          );
        })}
        <input
          id={id}
          type="text"
          role="combobox"
          autoComplete="off"
          spellCheck={false}
          autoFocus={autoFocus}
          aria-expanded={suggestions.length > 0}
          aria-controls={`${id}-list`}
          aria-activedescendant={suggestions[chosen] && `${id}-${chosen}`}
          value={typed}
          onChange={(event) => {
            setTyped(event.target.value);
            setChosen(0);
            setClosed(false);
          }}
          onPaste={(event) => {
            const people = parseAddresses(event.clipboardData.getData('text'));
            if (typed || people.length === 0 || !people.every((p) => looksValid(p.email))) return;
            event.preventDefault();
            add(people);
          }}
          onBlur={() => {
            addTyped();
            setClosed(true);
          }}
          onKeyDown={(event) => {
            const suggestion = suggestions[chosen];
            if (event.key === 'ArrowDown' && suggestion) {
              setChosen((chosen + 1) % suggestions.length);
            } else if (event.key === 'ArrowUp' && suggestion) {
              setChosen((chosen + suggestions.length - 1) % suggestions.length);
            } else if (event.key === 'Escape' && suggestion) {
              event.stopPropagation();
              setClosed(true);
            } else if ((event.key === 'Enter' || event.key === 'Tab') && suggestion) {
              add([suggestion]);
            } else if (
              [',', ';', 'Enter'].includes(event.key) &&
              !event.ctrlKey &&
              !event.metaKey
            ) {
              addTyped();
            } else if (event.key === 'Backspace' && typed === '' && value.length > 0) {
              onChange(value.slice(0, -1));
            } else return;
            event.preventDefault();
          }}
          className="h-7 min-w-[120px] flex-1 bg-transparent focus:outline-none"
        />
      </div>
      {suggestions.length > 0 && (
        <ul
          id={`${id}-list`}
          role="listbox"
          aria-label="Suggestions"
          className="absolute top-full left-16 z-10 mt-1 w-[min(340px,calc(100%-64px))] rounded-control bg-raised p-1.5 shadow-float"
        >
          {suggestions.map((person, index) => (
            <li
              key={person.email}
              id={`${id}-${index}`}
              role="option"
              aria-selected={index === chosen}
              // Keeps the focus in the field, so that it does not take the typed text first.
              onPointerDown={(event) => event.preventDefault()}
              onClick={() => add([person])}
              className="rounded-[6px] px-2.5 py-1 hover:bg-hover aria-selected:bg-selected"
            >
              <div className="truncate">{nameOf(person)}</div>
              {person.name && (
                <div className="truncate text-small text-ink-faint">{person.email}</div>
              )}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

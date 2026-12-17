import { useQuery } from '@tanstack/react-query';
import { PenLine, Plus, Sparkle, UsersRound } from 'lucide-react';
import { useDeferredValue, useState } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorState } from '@/components/feedback/ErrorState';
import { Waiting } from '@/components/feedback/Handoff';
import { Page } from '@/components/layout/Page';
import { Button } from '@/components/ui/Button';
import { IconButton } from '@/components/ui/IconButton';
import { SearchInput } from '@/components/ui/SearchInput';
import { Segmented } from '@/components/ui/Segmented';
import { useCompose } from '@/features/compose/composeStore';
import { peopleQuery } from '@/lib/api/mail';
import { nameOf, plural, shortTime } from '@/lib/utilities/format';
import type { Address } from '@/types/generated/Address';
import { ContactDialog } from './ContactDialog';
import { PersonPage } from './PersonPage';

export const writeTo = (address: Address) =>
  void useCompose.getState().start('new', undefined, () => ({ to: [address] }));

export function PeopleScreen() {
  const person = useNavigation((state) => state.person);
  return person ? <PersonPage key={person} email={person} /> : <PeopleList />;
}

/** Everyone in the contacts or in stored messages. */
function PeopleList() {
  const openPerson = useNavigation((state) => state.openPerson);
  const [typed, setTyped] = useState('');
  const [only, setOnly] = useState<'all' | 'contacts'>('all');
  const [adding, setAdding] = useState(false);
  const { data, error, refetch } = useQuery(peopleQuery(useDeferredValue(typed.trim())));
  const people = data?.filter((person) => only === 'all' || person.contact);
  return (
    <Page
      title="People"
      actions={
        <Button variant="primary" onClick={() => setAdding(true)}>
          <Plus size={16} aria-hidden />
          New contact
        </Button>
      }
    >
      <div className="mb-5 flex items-center gap-3">
        <SearchInput label="Find a person" value={typed} onChange={setTyped} />
        <Segmented
          label="Show"
          value={only}
          options={[
            { value: 'all', label: 'Everyone' },
            { value: 'contacts', label: 'Contacts' },
          ]}
          onChange={setOnly}
        />
      </div>
      {error ? (
        <ErrorState
          title="People could not be read"
          message={error.message}
          onRetry={() => void refetch()}
        />
      ) : !people ? (
        <Waiting rows={8} tall />
      ) : people.length === 0 ? (
        <EmptyState icon={UsersRound} title={typed ? 'No matches' : 'Nobody here yet'}>
          {!typed && 'People appear here once you exchange mail with them, or when you add them.'}
        </EmptyState>
      ) : (
        <ul aria-label="People" className="divide-y divide-line border-y border-line">
          {people.map(({ address, ...person }) => {
            const facts = [
              person.contact && 'Contact',
              person.received > 0 && `${person.received} received`,
              person.written > 0 && `${person.written} written`,
            ];
            return (
              <li key={address.email} className="flex items-center gap-3 py-2">
                <Initial name={nameOf(address)} />
                <button
                  type="button"
                  onClick={() => openPerson(address.email)}
                  className="min-w-0 flex-1 rounded-control text-left"
                >
                  <span className="flex items-baseline gap-1.5">
                    <span className="truncate font-medium">{nameOf(address)}</span>
                    {person.priority && (
                      <Sparkle size={12} className="shrink-0 text-accent" aria-label="Priority" />
                    )}
                    {person.lastAt && (
                      <span className="ml-auto shrink-0 text-small text-ink-faint">
                        {shortTime(new Date(person.lastAt), new Date())}
                      </span>
                    )}
                  </span>
                  <span className="block truncate text-small text-ink-faint">
                    {[address.email, ...facts].filter(Boolean).join(' · ')}
                  </span>
                </button>
                <IconButton
                  icon={PenLine}
                  label={`Write to ${nameOf(address)}`}
                  onClick={() => writeTo(address)}
                />
              </li>
            );
          })}
        </ul>
      )}
      {people && people.length > 0 && (
        <p className="mt-3 text-small text-ink-faint">
          {plural(people.length, 'person', 'people')}
        </p>
      )}
      {adding && (
        <ContactDialog
          contact={{ id: crypto.randomUUID(), name: '', emails: [], notes: '' }}
          exists={false}
          onClose={() => setAdding(false)}
        />
      )}
    </Page>
  );
}

export function Initial({ name, large }: { name: string; large?: boolean }) {
  return (
    <span
      aria-hidden
      className={`grid shrink-0 place-items-center rounded-full bg-accent-soft font-semibold text-accent uppercase ${large ? 'size-14 text-title' : 'size-9'}`}
    >
      {name.charAt(0)}
    </span>
  );
}

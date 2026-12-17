import { useQuery } from '@tanstack/react-query';
import { ArrowLeft, PenLine, Search, UserPlus } from 'lucide-react';
import { useState, type ReactNode } from 'react';
import { EVERYTHING, useNavigation } from '@/app/router/navigation';
import { ErrorState } from '@/components/feedback/ErrorState';
import { Waiting } from '@/components/feedback/Handoff';
import { Button } from '@/components/ui/Button';
import { Select } from '@/components/ui/TextField';
import { AttachmentRow } from '@/features/attachments/AttachmentsScreen';
import { dueLabel } from '@/features/followUps/useFollowUps';
import { CATEGORIES } from '@/features/mail/categories';
import { MessageLine } from '@/features/mail/MessageLine';
import { useActions } from '@/features/mail/useActions';
import { useNow } from '@/hooks/useNow';
import { accountsQuery, personQuery } from '@/lib/api/mail';
import { fullTime, nameOf } from '@/lib/utilities/format';
import type { PersonProfile } from '@/types/generated/PersonProfile';
import type { SenderPreference } from '@/types/generated/SenderPreference';
import { ContactDialog } from './ContactDialog';
import { Initial, writeTo } from './PeopleScreen';

export function PersonPage({ email }: { email: string }) {
  const openPerson = useNavigation((state) => state.openPerson);
  const { data, error, refetch } = useQuery(personQuery(email));
  return (
    <div className="min-w-0 flex-1 overflow-y-auto">
      <div className="mx-auto max-w-[980px] px-6 pt-6 pb-16">
        <Button variant="ghost" className="mb-4 -ml-3" onClick={() => openPerson(null)}>
          <ArrowLeft size={16} aria-hidden />
          People
        </Button>
        {error && (
          <ErrorState
            title="This person could not be read"
            message={error.message}
            onRetry={() => void refetch()}
          />
        )}
        {!data && !error && <Waiting rows={6} tall />}
        {data && <Profile person={data} />}
      </div>
    </div>
  );
}

function Profile({ person }: { person: PersonProfile }) {
  const openSearch = useNavigation((state) => state.openSearch);
  const { data: accounts = [] } = useQuery(accountsQuery);
  const actions = useActions();
  const now = useNow();
  const [editing, setEditing] = useState(false);
  const { address, contact } = person;
  const name = contact?.name || nameOf(address);
  const last = Math.max(person.lastReceivedAt ?? 0, person.lastSentAt ?? 0);
  const facts: [string, string][] = [
    ['Received from them', person.received.toLocaleString()],
    ['Sent to them', person.sent.toLocaleString()],
    ['First message', person.firstAt ? fullTime(new Date(person.firstAt)) : 'None stored'],
    ['Last message', last ? fullTime(new Date(last)) : 'None stored'],
    [
      'Through',
      accounts
        .filter((info) => person.accountIds.includes(info.account.id))
        .map((info) => info.account.name)
        .join(', ') || 'No account yet',
    ],
  ];
  return (
    <>
      <header className="mb-8 flex flex-wrap items-center gap-4">
        <Initial name={name} large />
        <div className="min-w-[200px] flex-1">
          <h1 className="truncate text-title font-semibold">{name}</h1>
          <p className="selectable truncate text-ink-soft">
            {(contact?.emails ?? [address.email]).join(', ')}
          </p>
        </div>
        <div className="flex flex-wrap gap-2">
          <Button variant="primary" onClick={() => writeTo({ name, email: address.email })}>
            <PenLine size={15} strokeWidth={1.75} aria-hidden />
            Write
          </Button>
          <Button onClick={() => openSearch(`from:${address.email}`)}>
            <Search size={15} strokeWidth={1.75} aria-hidden />
            Their messages
          </Button>
          <Button onClick={() => setEditing(true)}>
            {!contact && <UserPlus size={15} strokeWidth={1.75} aria-hidden />}
            {contact ? 'Edit contact' : 'Add to contacts'}
          </Button>
        </div>
      </header>

      <div className="grid gap-x-12 lg:grid-cols-[1fr_300px]">
        <div className="min-w-0">
          {person.followUps.length > 0 && (
            <Part title="Follow-ups">
              <ul>
                {person.followUps.map((followUp) => {
                  const due = dueLabel(followUp.dueAt, now);
                  return (
                    <li key={followUp.id}>
                      <button
                        type="button"
                        onClick={() => void actions.showId(followUp.messageId)}
                        className="-mx-2 flex w-[calc(100%+16px)] gap-3 rounded-control px-2 py-1.5 text-left hover:bg-hover"
                      >
                        <span className="truncate">{followUp.subject || 'No subject'}</span>
                        <span
                          className={`ml-auto shrink-0 text-small ${due.overdue && followUp.state === 'open' ? 'text-danger' : 'text-ink-faint'}`}
                        >
                          {followUp.state === 'open' ? due.text : 'Completed'}
                        </span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            </Part>
          )}
          <Part title="Messages">
            {person.messages.length === 0 ? (
              <p className="py-2 text-ink-faint">No messages are stored.</p>
            ) : (
              <ul>
                {person.messages.map((message) => (
                  <MessageLine
                    key={message.id}
                    message={message}
                    actions={actions}
                    onOpen={() => actions.show(message, EVERYTHING)}
                  />
                ))}
              </ul>
            )}
          </Part>
          {person.attachments.length > 0 && (
            <Part title="Files">
              <ul className="divide-y divide-line">
                {person.attachments.map((file, index) => (
                  <AttachmentRow key={`${file.messageId}/${file.id ?? index}`} file={file} plain />
                ))}
              </ul>
            </Part>
          )}
        </div>
        <div>
          <Part title="At a glance">
            <dl className="flex flex-col gap-2 pt-2">
              {facts.map(([label, value]) => (
                <div key={label}>
                  <dt className="text-small text-ink-faint">{label}</dt>
                  <dd className="text-pretty">{value}</dd>
                </div>
              ))}
            </dl>
          </Part>
          {contact?.notes && (
            <Part title="Notes">
              <p className="selectable pt-2 wrap-anywhere whitespace-pre-wrap">{contact.notes}</p>
            </Part>
          )}
          <Part title="Their mail">
            <Preference person={person} />
          </Part>
        </div>
      </div>
      {editing && (
        <ContactDialog
          contact={
            contact ?? {
              id: crypto.randomUUID(),
              name: address.name,
              emails: [address.email],
              notes: '',
            }
          }
          exists={contact !== null}
          onClose={() => setEditing(false)}
        />
      )}
    </>
  );
}

const PRIORITIES = [
  { value: 'auto', label: 'Decided by VELORA' },
  { value: 'yes', label: 'Always a priority' },
  { value: 'no', label: 'Never a priority' },
] as const;

function Preference({ person }: { person: PersonProfile }) {
  const actions = useActions();
  const current: SenderPreference = person.preference ?? {
    email: person.address.email,
    category: null,
    priority: null,
    notSpam: false,
  };
  const change = (part: Partial<SenderPreference>) =>
    void actions.prefer({ ...current, ...part }, 'Saved. It applies to their earlier mail too.');
  return (
    <div className="flex flex-col gap-3 pt-2">
      <Select
        label="Priority"
        value={current.priority === null ? 'auto' : current.priority ? 'yes' : 'no'}
        options={PRIORITIES}
        onChange={(value) => change({ priority: value === 'auto' ? null : value === 'yes' })}
      />
      <Select
        label="Sorted as"
        value={current.category ?? ''}
        options={[{ value: '', label: 'Decided by VELORA' }, ...CATEGORIES]}
        onChange={(category) => change({ category: category || null })}
      />
    </div>
  );
}

function Part({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mb-8">
      <h2 className="mb-1 border-b border-line-strong pb-2 font-semibold">{title}</h2>
      {children}
    </section>
  );
}

import { useQuery } from '@tanstack/react-query';
import { Glyph } from '@/components/ui/Glyph';
import { useState } from 'react';
import { PLACES } from '@/app/router/places';
import { TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Segmented } from '@/components/ui/Segmented';
import { Switch } from '@/components/ui/Switch';
import { ArrangeDialog } from '@/features/home/ArrangeDialog';
import { categoryLabel } from '@/features/mail/categories';
import { mailboxLabel } from '@/features/mail/views';
import { useActions } from '@/features/mail/useActions';
import { accountsQuery, mailboxesQuery, senderPreferencesQuery } from '@/lib/api/mail';
import { START_SCREENS } from './options';
import { Row, Section } from './Section';
import { useSettings, useUpdateSettings } from './useSettings';

type Flag =
  | 'smartInbox'
  | 'priorityContacts'
  | 'priorityConversations'
  | 'priorityMarked'
  | 'followUpSuggestions';

const SORTING: readonly { name: Flag; label: string; hint: string }[] = [
  {
    name: 'smartInbox',
    label: 'Show kinds of mail above the inbox',
    hint: 'Sorts by fixed rules on this computer. Messages stay where they are.',
  },
  {
    name: 'priorityContacts',
    label: 'Contacts are a priority',
    hint: 'People in your contacts, when they write to you directly.',
  },
  {
    name: 'priorityConversations',
    label: 'Conversations I take part in are a priority',
    hint: 'Answers to what you wrote.',
  },
  {
    name: 'priorityMarked',
    label: 'Mail marked as important is a priority',
    hint: 'When the sender marked it so. Bulk mail is never included.',
  },
  {
    name: 'followUpSuggestions',
    label: 'Suggest follow-ups',
    hint: 'Finds questions without an answer. A reminder is only set when you choose it.',
  },
];

export function WorkspaceSection() {
  const settings = useSettings();
  const update = useUpdateSettings();
  const [arranging, setArranging] = useState(false);
  const { sidebarHidden: hidden } = settings;
  return (
    <>
      <Section title="Start">
        <Row label="When VELORA opens, show">
          {(id) => (
            <Segmented
              labelledBy={id}
              value={settings.startScreen}
              options={START_SCREENS}
              onChange={(startScreen) => update({ startScreen })}
            />
          )}
        </Row>
        <Row label="Command Centre" hint="Choose its parts and their order.">
          {() => (
            <Button onClick={() => setArranging(true)}>
              <Glyph name="grid" />
              Arrange…
            </Button>
          )}
        </Row>
      </Section>

      <Section title="Sorting and priority">
        {SORTING.map(({ name, label, hint }) => (
          <Row key={name} label={label} hint={hint}>
            {(id) => (
              <Switch
                labelledBy={id}
                checked={settings[name]}
                onChange={(on) => update({ [name]: on })}
              />
            )}
          </Row>
        ))}
        <Senders />
      </Section>

      <Section title="Sidebar">
        {PLACES.filter((place) => !place.fixed).map(({ id: place, title }) => (
          <Row key={place} label={title}>
            {(id) => (
              <Switch
                labelledBy={id}
                checked={!hidden.includes(place)}
                onChange={(on) =>
                  update({
                    sidebarHidden: on ? hidden.filter((id) => id !== place) : [...hidden, place],
                  })
                }
              />
            )}
          </Row>
        ))}
        <Pinned />
      </Section>
      {arranging && <ArrangeDialog onClose={() => setArranging(false)} />}
    </>
  );
}

/** What the person decided about senders, so that it can be taken back. */
function Senders() {
  const { data = [] } = useQuery(senderPreferencesQuery);
  const actions = useActions();
  if (data.length === 0) return null;
  return (
    <div className="py-3">
      <p className="font-medium">Your choices for senders</p>
      <ul>
        {data.map((preference) => {
          const { email, category, priority, notSpam } = preference;
          const says = [
            category && `sorted as ${categoryLabel(category)}`,
            priority !== null && (priority ? 'always a priority' : 'never a priority'),
            notSpam && 'not spam',
          ];
          return (
            <li key={email} className="flex items-baseline gap-3 py-1">
              <span className="min-w-0 truncate">{email}</span>
              <span className="mr-auto shrink-0 text-small text-ink-faint">
                {says.filter(Boolean).join(', ')}
              </span>
              <TextButton
                onClick={() =>
                  void actions.prefer(
                    { email, category: null, priority: null, notSpam: false },
                    `VELORA decides about mail from ${email} again.`,
                  )
                }
              >
                Forget
              </TextButton>
            </li>
          );
        })}
      </ul>
    </div>
  );
}

function Pinned() {
  const { pinnedMailboxes: pinned } = useSettings();
  const update = useUpdateSettings();
  const { data: accounts = [] } = useQuery(accountsQuery);
  const { data: mailboxes = [] } = useQuery(mailboxesQuery);
  const own = mailboxes.filter((mailbox) => mailbox.role !== 'inbox');
  if (own.length === 0) return null;
  return (
    <details className="py-3">
      <summary className="w-fit rounded-control">
        Mailboxes to keep at hand{pinned.length > 0 && ` (${pinned.length})`}
      </summary>
      <ul className="mt-1">
        {own.map((mailbox) => {
          const on = pinned.includes(mailbox.id);
          const account = accounts.find((info) => info.account.id === mailbox.accountId);
          return (
            <li key={mailbox.id}>
              <label className="flex items-center gap-2.5 py-1">
                <input
                  type="checkbox"
                  checked={on}
                  onChange={() =>
                    update({
                      pinnedMailboxes: on
                        ? pinned.filter((id) => id !== mailbox.id)
                        : [...pinned, mailbox.id],
                    })
                  }
                  className="size-4 accent-accent"
                />
                {mailbox.role ? mailboxLabel(mailbox) : mailbox.path}
                {accounts.length > 1 && (
                  <span className="text-small text-ink-faint">{account?.account.name}</span>
                )}
              </label>
            </li>
          );
        })}
      </ul>
    </details>
  );
}

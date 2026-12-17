import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Plus, X } from 'lucide-react';
import { useId, useState } from 'react';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import { IconButton } from '@/components/ui/IconButton';
import { Switch } from '@/components/ui/Switch';
import { Select, TextField, type Choice } from '@/components/ui/TextField';
import { CATEGORIES } from '@/features/mail/categories';
import { mailboxLabel } from '@/features/mail/views';
import { messageOf } from '@/lib/api/attempt';
import { accountsQuery, labelsQuery, mailboxesQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { nameOf, plural, shortTime } from '@/lib/utilities/format';
import type { Rule } from '@/types/generated/Rule';
import type { RuleCondition } from '@/types/generated/RuleCondition';
import { conditionFor, FIELD_NAMES, FIELDS, fromKey, toKey } from './ruleText';

function useActionChoices(accountId: string | null): Choice<string>[] {
  const { data: mailboxes = [] } = useQuery(mailboxesQuery);
  const { data: labels = [] } = useQuery(labelsQuery);
  return [
    { value: 'markRead', label: 'Mark as read' },
    { value: 'star', label: 'Star' },
    { value: 'archive', label: 'Archive' },
    { value: 'trash', label: 'Move to trash' },
    { value: 'setPriority:true', label: 'Make a priority' },
    { value: 'setPriority:false', label: 'Never a priority' },
    { value: 'followUp', label: 'Remind me to answer' },
    { value: 'silence', label: 'Do not notify me' },
    ...labels.map((label) => ({ value: `label:${label.id}`, label: `Label “${label.name}”` })),
    ...CATEGORIES.map(({ value, label }) => ({
      value: `setCategory:${value}`,
      label: `Sort as ${label}`,
    })),
    // A message can only move within its account.
    ...mailboxes
      .filter((mailbox) => mailbox.accountId === accountId && mailbox.role !== 'inbox')
      .map((mailbox) => ({
        value: `move:${mailbox.id}`,
        label: `Move to ${mailbox.role ? mailboxLabel(mailbox) : mailbox.path}`,
      })),
  ];
}

const complete = (rule: Rule) =>
  rule.actions.length > 0 && rule.conditions.every((condition) => condition.value.trim() !== '');

export function RuleDialog({ initial, onClose }: { initial: Rule; onClose: () => void }) {
  const client = useQueryClient();
  const stopId = useId();
  const { data: accounts = [] } = useQuery(accountsQuery);
  const [rule, setRule] = useState(initial);
  const [problem, setProblem] = useState<string | null>(null);
  const choices = useActionChoices(rule.accountId);
  const test = useMutation({
    mutationFn: () => call('rule_preview', { rule: { ...rule, name: rule.name.trim() || 'Test' } }),
  });
  const change = (part: Partial<Rule>) => {
    setRule({ ...rule, ...part });
    test.reset();
  };

  const save = async () => {
    try {
      await call('rule_save', { rule: { ...rule, name: rule.name.trim() } });
      await refresh(client, 'rules');
      onClose();
    } catch (error) {
      setProblem(messageOf(error));
    }
  };

  return (
    <Dialog title={initial.name ? 'Edit rule' : 'New rule'} wide onClose={onClose}>
      <form
        className="flex flex-col gap-4"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <div className="grid grid-cols-2 gap-3">
          <TextField
            label="Name"
            autoFocus
            value={rule.name}
            onChange={(event) => change({ name: event.target.value })}
          />
          <Select
            label="For mail to"
            value={rule.accountId ?? ''}
            options={[
              { value: '', label: 'All accounts' },
              ...accounts.map(({ account }) => ({ value: account.id, label: account.name })),
            ]}
            onChange={(id) =>
              change({
                accountId: id || null,
                // Mailboxes belong to one account.
                actions: rule.actions.filter((action) => action.type !== 'move'),
              })
            }
          />
        </div>

        <fieldset className="flex flex-col gap-2">
          <legend className="mb-2 font-medium">If a new message matches</legend>
          {rule.conditions.length > 1 && (
            <Select
              bare
              label="How many conditions must match"
              className="w-48"
              value={rule.matchAll ? 'all' : 'any'}
              options={[
                { value: 'all', label: 'all of these' },
                { value: 'any', label: 'any of these' },
              ]}
              onChange={(value) => change({ matchAll: value === 'all' })}
            />
          )}
          {rule.conditions.map((condition, index) => (
            <div key={index} className="flex gap-2">
              <Select
                bare
                label="Part of the message"
                className="w-32 shrink-0"
                value={condition.field}
                options={FIELD_NAMES.map((name) => ({ value: name, label: FIELDS[name].label }))}
                onChange={(field) =>
                  change({ conditions: rule.conditions.with(index, conditionFor(field)) })
                }
              />
              <Select
                bare
                label="Test"
                className="w-36 shrink-0"
                value={condition.test}
                options={FIELDS[condition.field].tests}
                onChange={(test) =>
                  change({ conditions: rule.conditions.with(index, { ...condition, test }) })
                }
              />
              <Value
                condition={condition}
                onChange={(value) =>
                  change({ conditions: rule.conditions.with(index, { ...condition, value }) })
                }
              />
              <IconButton
                icon={X}
                label="Remove condition"
                disabled={rule.conditions.length === 1}
                onClick={() => change({ conditions: rule.conditions.toSpliced(index, 1) })}
              />
            </div>
          ))}
          <Button
            variant="ghost"
            className="self-start"
            onClick={() => change({ conditions: [...rule.conditions, conditionFor('from')] })}
          >
            <Plus size={15} aria-hidden />
            Add condition
          </Button>
        </fieldset>

        <fieldset className="flex flex-col gap-2">
          <legend className="mb-2 font-medium">Then</legend>
          {rule.actions.map((action, index) => (
            <div key={index} className="flex items-center gap-2">
              <Select
                bare
                label="Action"
                className="flex-1"
                value={toKey(action)}
                options={choices}
                onChange={(key) => change({ actions: rule.actions.with(index, fromKey(key)) })}
              />
              {action.type === 'followUp' && (
                <label className="flex items-center gap-2 text-small text-ink-soft">
                  after
                  <input
                    type="number"
                    aria-label="Days"
                    min={1}
                    max={365}
                    value={action.days}
                    onChange={(event) => {
                      const days = Math.max(1, Math.min(365, Number(event.target.value) || 1));
                      change({ actions: rule.actions.with(index, { type: 'followUp', days }) });
                    }}
                    className="h-9 w-16 rounded-control border border-line-strong bg-transparent px-2 focus:border-accent focus:outline-none"
                  />
                  days
                </label>
              )}
              <IconButton
                icon={X}
                label="Remove action"
                disabled={rule.actions.length === 1}
                onClick={() => change({ actions: rule.actions.toSpliced(index, 1) })}
              />
            </div>
          ))}
          <Button
            variant="ghost"
            className="self-start"
            onClick={() => change({ actions: [...rule.actions, { type: 'star' }] })}
          >
            <Plus size={15} aria-hidden />
            Add action
          </Button>
          {!rule.accountId && (
            <p className="text-small text-ink-faint">
              To move messages to a mailbox, choose one account above.
            </p>
          )}
        </fieldset>

        <div className="flex items-center justify-between gap-4">
          <span id={stopId}>Skip the rules below when this one matches</span>
          <Switch labelledBy={stopId} checked={rule.stop} onChange={(stop) => change({ stop })} />
        </div>

        <section aria-label="Test" className="rounded-control bg-hover p-3">
          <div className="flex items-center gap-3">
            <p className="mr-auto text-small text-pretty text-ink-soft">
              {test.data
                ? `${test.data.messages.length} of the latest ${plural(test.data.checked, 'message')} would match. Nothing was changed.`
                : 'See which stored messages this would match. Nothing is changed.'}
            </p>
            <Button disabled={!complete(rule) || test.isPending} onClick={() => test.mutate()}>
              {test.isPending ? 'Testing…' : 'Test'}
            </Button>
          </div>
          {test.error && (
            <p role="alert" className="mt-2 text-small text-danger">
              {test.error.message}
            </p>
          )}
          {test.data && test.data.messages.length > 0 && (
            <ul
              aria-label="Matching messages"
              className="mt-2 max-h-32 overflow-y-auto border-t border-line pt-1.5 text-small"
            >
              {test.data.messages.map((message) => (
                <li key={message.id} className="flex gap-2 py-0.5">
                  <span className="max-w-[40%] shrink-0 truncate font-medium">
                    {nameOf(message.from)}
                  </span>
                  <span className="truncate text-ink-soft">{message.subject || 'No subject'}</span>
                  <span className="ml-auto shrink-0 text-ink-faint">
                    {shortTime(new Date(message.receivedAt), new Date())}
                  </span>
                </li>
              ))}
            </ul>
          )}
        </section>

        {problem && (
          <p role="alert" className="text-danger">
            {problem}
          </p>
        )}
        <div className="flex justify-end gap-2">
          <Button variant="ghost" onClick={onClose}>
            Cancel
          </Button>
          <Button type="submit" variant="primary" disabled={!rule.name.trim() || !complete(rule)}>
            Save rule
          </Button>
        </div>
      </form>
    </Dialog>
  );
}

interface ValueProps {
  condition: RuleCondition;
  onChange: (value: string) => void;
}

/** What a condition compares with, in the form that its field needs. */
function Value({ condition: { field, value }, onChange }: ValueProps) {
  if (field === 'attachment' || field === 'category') {
    const options =
      field === 'category'
        ? CATEGORIES
        : [
            { value: 'yes', label: 'Yes' },
            { value: 'no', label: 'No' },
          ];
    return (
      <Select
        bare
        label="Value"
        className="min-w-0 flex-1"
        value={value}
        options={options}
        onChange={onChange}
      />
    );
  }
  const type = field === 'size' ? 'number' : field === 'date' ? 'date' : 'text';
  return (
    <input
      type={type}
      aria-label={type === 'text' ? 'Words' : 'Value'}
      min={type === 'number' ? 0 : undefined}
      value={value}
      onChange={(event) => onChange(event.target.value)}
      className="h-9 min-w-0 flex-1 rounded-control border border-line-strong bg-transparent px-3 focus:border-accent focus:outline-none"
    />
  );
}

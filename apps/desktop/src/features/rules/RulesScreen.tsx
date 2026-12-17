import { useQuery, useQueryClient } from '@tanstack/react-query';
import { ArrowDown, ArrowUp, HardDrive, Plus, Workflow } from 'lucide-react';
import { useId, useState } from 'react';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorState } from '@/components/feedback/ErrorState';
import { Waiting } from '@/components/feedback/Handoff';
import { Page } from '@/components/layout/Page';
import { Banner, TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Confirm } from '@/components/ui/Confirm';
import { IconButton } from '@/components/ui/IconButton';
import { Switch } from '@/components/ui/Switch';
import { useActions } from '@/features/mail/useActions';
import { attempt } from '@/lib/api/attempt';
import {
  accountsQuery,
  labelsQuery,
  mailboxesQuery,
  refresh,
  ruleRunsQuery,
  rulesQuery,
} from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { nameOf, shortTime } from '@/lib/utilities/format';
import type { Rule } from '@/types/generated/Rule';
import { RuleDialog } from './RuleDialog';
import { blankRule, describeAction, describeCondition } from './ruleText';

/** Rules that sort new mail, in the order in which they run. */
export function RulesScreen() {
  const client = useQueryClient();
  const { data: rules, error, refetch } = useQuery(rulesQuery);
  const [editing, setEditing] = useState<Rule | null>(null);
  const [deleting, setDeleting] = useState<Rule | null>(null);

  const run = async (work: Promise<unknown>) => {
    await attempt(work);
    await refresh(client, 'rules', 'ruleRuns');
  };
  const move = (index: number, offset: number) => {
    const ids = (rules ?? []).map((rule) => rule.id);
    const [id] = ids.splice(index, 1);
    if (id) ids.splice(index + offset, 0, id);
    void run(call('rules_order', { ids }));
  };

  return (
    <Page
      title="Rules"
      intro="Rules sort new mail as it arrives in an inbox, from top to bottom."
      actions={
        <Button variant="primary" onClick={() => setEditing(blankRule())}>
          <Plus size={16} aria-hidden />
          New rule
        </Button>
      }
    >
      <div className="mb-6">
        <Banner icon={HardDrive}>
          These rules run in VELORA on this computer, so only while it is running. Your mail server
          does not know about them. Rules that you set up there keep working separately and are not
          shown here.
        </Banner>
      </div>
      {error && (
        <ErrorState
          title="Rules could not be read"
          message={error.message}
          onRetry={() => void refetch()}
        />
      )}
      {!rules && !error && <Waiting tall />}
      {rules?.length === 0 && (
        <EmptyState icon={Workflow} title="No rules yet">
          For example: label every invoice, or keep one sender from interrupting you.
        </EmptyState>
      )}
      <ol className="mb-9 divide-y divide-line border-y border-line empty:hidden">
        {rules?.map((rule, index) => (
          <Entry
            key={rule.id}
            rule={rule}
            onToggle={(enabled) => void run(call('rule_save', { rule: { ...rule, enabled } }))}
            onEdit={() => setEditing(rule)}
            onDelete={() => setDeleting(rule)}
            {...(index > 0 && { onUp: () => move(index, -1) })}
            {...(index < rules.length - 1 && { onDown: () => move(index, 1) })}
          />
        ))}
      </ol>
      {rules && rules.length > 0 && <History rules={rules} />}
      {editing && <RuleDialog initial={editing} onClose={() => setEditing(null)} />}
      {deleting && (
        <Confirm
          title={`Delete the rule “${deleting.name}”?`}
          action="Delete rule"
          onClose={() => setDeleting(null)}
          onConfirm={() => run(call('rule_delete', { id: deleting.id }))}
        >
          Messages it already sorted stay where they are.
        </Confirm>
      )}
    </Page>
  );
}

interface EntryProps {
  rule: Rule;
  onToggle: (enabled: boolean) => void;
  onEdit: () => void;
  onDelete: () => void;
  onUp?: () => void;
  onDown?: () => void;
}

function Entry({ rule, onToggle, onEdit, onDelete, onUp, onDown }: EntryProps) {
  const id = useId();
  const { data: accounts = [] } = useQuery(accountsQuery);
  const { data: mailboxes = [] } = useQuery(mailboxesQuery);
  const { data: labels = [] } = useQuery(labelsQuery);
  const account = accounts.find((info) => info.account.id === rule.accountId)?.account.name;
  const conditions = rule.conditions.map(describeCondition).join(rule.matchAll ? ' and ' : ' or ');
  const actions = rule.actions
    .map((action) => describeAction(action, { mailboxes, labels }))
    .join(', ');
  return (
    <li className="flex flex-wrap items-center gap-x-3 gap-y-1 py-3">
      <span className="flex flex-col">
        <IconButton
          icon={ArrowUp}
          label={`Run ${rule.name} earlier`}
          className="size-6!"
          disabled={!onUp}
          onClick={onUp}
        />
        <IconButton
          icon={ArrowDown}
          label={`Run ${rule.name} later`}
          className="size-6!"
          disabled={!onDown}
          onClick={onDown}
        />
      </span>
      <div className={`min-w-[220px] flex-1 ${rule.enabled ? '' : 'opacity-60'}`}>
        <div id={id} className="truncate font-medium">
          {rule.name}
        </div>
        <div className="text-small text-pretty text-ink-soft">
          If {conditions}: {actions}
          {rule.stop && ', then stop'}.
        </div>
        {account && <div className="text-small text-ink-faint">Only for {account}</div>}
      </div>
      <TextButton onClick={onEdit}>Edit</TextButton>
      <TextButton onClick={onDelete}>Delete</TextButton>
      <Switch labelledBy={id} checked={rule.enabled} onChange={onToggle} />
    </li>
  );
}

function History({ rules }: { rules: Rule[] }) {
  const { data: runs } = useQuery(ruleRunsQuery);
  const { showId } = useActions();
  if (!runs) return null;
  return (
    <section>
      <h2 className="border-b border-line-strong pb-2 font-semibold">What the rules did</h2>
      {runs.length === 0 && <p className="py-3 text-ink-faint">No rule has matched yet.</p>}
      <ul className="divide-y divide-line">
        {runs.map((run) => {
          const { messageId } = run;
          return (
            <li key={run.id} className="flex items-baseline gap-3 py-2 text-small">
              <time
                dateTime={new Date(run.at).toISOString()}
                className="w-16 shrink-0 text-ink-faint tabular-nums"
              >
                {shortTime(new Date(run.at), new Date())}
              </time>
              <button
                type="button"
                disabled={!messageId}
                onClick={() => messageId && void showId(messageId)}
                className="min-w-0 flex-1 rounded-control text-left"
              >
                <span className="block truncate text-base">
                  {run.subject || 'No subject'}
                  <span className="text-ink-faint"> · {nameOf(run.from)}</span>
                </span>
                <span className="block text-ink-soft">
                  {rules.find((rule) => rule.id === run.ruleId)?.name}: {run.actions}
                </span>
                {run.error && <span className="block text-danger">{run.error}</span>}
              </button>
            </li>
          );
        })}
      </ul>
    </section>
  );
}

import { CATEGORIES } from '@/features/mail/categories';
import { plural } from '@/lib/utilities/format';
import type { Label } from '@/types/generated/Label';
import type { Mailbox } from '@/types/generated/Mailbox';
import type { Rule } from '@/types/generated/Rule';
import type { RuleAction } from '@/types/generated/RuleAction';
import type { RuleCondition } from '@/types/generated/RuleCondition';
import type { RuleField } from '@/types/generated/RuleField';
import type { RuleTest } from '@/types/generated/RuleTest';

interface FieldInfo {
  label: string;
  /** The first one is chosen for a new condition. Mirrors RuleField::tests in Rust. */
  tests: readonly { value: RuleTest; label: string }[];
  start: string;
}

const TEXT = [
  { value: 'contains', label: 'contains' },
  { value: 'notContains', label: 'does not contain' },
  { value: 'is', label: 'is exactly' },
] as const;

export const FIELDS: Record<RuleField, FieldInfo> = {
  from: { label: 'Sender', tests: TEXT, start: '' },
  to: { label: 'Recipient', tests: TEXT, start: '' },
  subject: { label: 'Subject', tests: TEXT, start: '' },
  body: { label: 'Text', tests: TEXT, start: '' },
  fileName: { label: 'File name', tests: TEXT, start: '' },
  attachment: {
    label: 'Attachments',
    tests: [{ value: 'is', label: 'has any' }],
    start: 'yes',
  },
  size: {
    label: 'Size in MB',
    tests: [
      { value: 'over', label: 'is over' },
      { value: 'under', label: 'is under' },
    ],
    start: '10',
  },
  date: {
    label: 'Day of arrival',
    tests: [
      { value: 'over', label: 'is after' },
      { value: 'under', label: 'is before' },
    ],
    start: '',
  },
  category: { label: 'Kind', tests: [{ value: 'is', label: 'is' }], start: 'newsletters' },
};
export const FIELD_NAMES = Object.keys(FIELDS) as RuleField[];

export const conditionFor = (field: RuleField): RuleCondition => ({
  field,
  test: FIELDS[field].tests[0]!.value,
  value: FIELDS[field].start,
});

export const blankRule = (): Rule => ({
  id: crypto.randomUUID(),
  name: '',
  enabled: true,
  accountId: null,
  matchAll: true,
  conditions: [conditionFor('from')],
  actions: [{ type: 'markRead' }],
  stop: false,
});

/** Actions as single strings, so that they fit a drop-down list. */
export function toKey(action: RuleAction): string {
  switch (action.type) {
    case 'move':
      return `move:${action.mailboxId}`;
    case 'label':
      return `label:${action.labelId}`;
    case 'setPriority':
      return `setPriority:${action.on}`;
    case 'setCategory':
      return `setCategory:${action.category}`;
    default:
      return action.type;
  }
}

export function fromKey(key: string): RuleAction {
  const [type = '', value = ''] = key.split(/:(.*)/s);
  switch (type) {
    case 'move':
      return { type, mailboxId: value };
    case 'label':
      return { type, labelId: value };
    case 'setPriority':
      return { type, on: value === 'true' };
    case 'setCategory':
      return { type, category: CATEGORIES.find((c) => c.value === value)?.value ?? 'other' };
    case 'followUp':
      return { type, days: 3 };
    default:
      return { type } as RuleAction;
  }
}

export function describeCondition({ field, test, value }: RuleCondition): string {
  if (field === 'attachment')
    return value === 'yes' ? 'it has attachments' : 'it has no attachments';
  const { label, tests } = FIELDS[field];
  const name = tests.find((option) => option.value === test)?.label ?? test;
  const shown =
    field === 'category' ? (CATEGORIES.find((c) => c.value === value)?.label ?? value) : value;
  return `${label.toLowerCase()} ${name} “${shown}”`;
}

export function describeAction(
  action: RuleAction,
  { mailboxes, labels }: { mailboxes: Mailbox[]; labels: Label[] },
): string {
  switch (action.type) {
    case 'markRead':
      return 'mark as read';
    case 'star':
      return 'star';
    case 'archive':
      return 'archive';
    case 'trash':
      return 'move to trash';
    case 'move':
      return `move to ${mailboxes.find(({ id }) => id === action.mailboxId)?.name ?? 'a deleted mailbox'}`;
    case 'label':
      return `label “${labels.find(({ id }) => id === action.labelId)?.name ?? 'deleted'}”`;
    case 'setPriority':
      return action.on ? 'make a priority' : 'never a priority';
    case 'setCategory':
      return `sort as ${CATEGORIES.find((c) => c.value === action.category)?.label ?? 'Other'}`;
    case 'followUp':
      return `remind me in ${plural(action.days, 'day')}`;
    case 'silence':
      return 'do not notify';
  }
}

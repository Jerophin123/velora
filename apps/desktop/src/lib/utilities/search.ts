const dayStart = (date: Date, days = 0) =>
  new Date(date.getFullYear(), date.getMonth(), date.getDate() + days).getTime();

/** The local start of the day that was typed, or null when it is not one. */
export function parseDay(text: string, now: Date): number | null {
  const word = text.toLowerCase();
  if (word === 'today') return dayStart(now);
  if (word === 'yesterday') return dayStart(now, -1);
  const back = /^(\d{1,4})([dwmy])$/.exec(word);
  if (back) {
    const count = Number(back[1]);
    const unit = back[2];
    if (unit === 'd' || unit === 'w') return dayStart(now, -count * (unit === 'w' ? 7 : 1));
    const months = unit === 'y' ? count * 12 : count;
    return new Date(now.getFullYear(), now.getMonth() - months, now.getDate()).getTime();
  }
  const day = /^(\d{4})-(\d{1,2})-(\d{1,2})$/.exec(word);
  if (!day) return null;
  const [year, month, date] = [Number(day[1]), Number(day[2]), Number(day[3])];
  const start = new Date(year, month - 1, date);
  return start.getMonth() === month - 1 && start.getDate() === date ? start.getTime() : null;
}

/**
 * Turns the days in a search into moments. The core stores moments and does not know the person's
 * time zone, so `after:yesterday` and `on:2026-03-03` are worked out here.
 */
export function localDates(query: string, now: Date): string {
  return splitTokens(query)
    .map((token) => {
      const [key, value] = operatorOf(token);
      if (key !== 'after' && key !== 'before' && key !== 'on') return token;
      const start = parseDay(value, now);
      if (start === null) return token;
      if (key !== 'on') return `${key}:${start}`;
      // Ends at the next local midnight, also on days with 23 or 25 hours.
      return `after:${start} before:${dayStart(new Date(start), 1)}`;
    })
    .join(' ');
}

/** Splits on spaces, except inside quotes. The quotes stay. */
const splitTokens = (query: string): string[] => query.match(/(?:[^\s"]+|"[^"]*"?)+/g) ?? [];

function operatorOf(token: string): [string, string] {
  const at = token.indexOf(':');
  if (at < 1) return ['', token];
  return [token.slice(0, at).toLowerCase(), token.slice(at + 1).replaceAll('"', '')];
}

const TEXTS = [
  'from',
  'to',
  'subject',
  'filename',
  'account',
  'in',
  'label',
  'category',
  'after',
  'before',
  'larger',
] as const;
const MARKS = ['unread', 'starred', 'priority'] as const;

/** The parts of a search that the filter form shows. Everything else stays in `words`. */
export type SearchFields = { words: string; attachment: boolean } & Record<
  (typeof TEXTS)[number],
  string
> &
  Record<(typeof MARKS)[number], boolean>;

export const NO_FIELDS: SearchFields = {
  words: '',
  from: '',
  to: '',
  subject: '',
  filename: '',
  account: '',
  in: '',
  label: '',
  category: '',
  after: '',
  before: '',
  larger: '',
  attachment: false,
  unread: false,
  starred: false,
  priority: false,
};

export function parseSearch(query: string): SearchFields {
  const fields = { ...NO_FIELDS };
  const words: string[] = [];
  for (const token of splitTokens(query)) {
    const [key, value] = operatorOf(token);
    const text = TEXTS.find((name) => name === key);
    const mark = key === 'is' ? MARKS.find((name) => name === value) : undefined;
    if (text && value && !fields[text]) fields[text] = value;
    else if (key === 'has' && value.startsWith('attach')) fields.attachment = true;
    else if (mark) fields[mark] = true;
    else words.push(token);
  }
  fields.words = words.join(' ');
  return fields;
}

/** A value as an operator takes it. */
export function quoted(text: string): string {
  const clean = text.replaceAll('"', '').trim();
  return /\s/.test(clean) ? `"${clean}"` : clean;
}

export function buildSearch(fields: SearchFields): string {
  const parts = [fields.words.trim()];
  for (const name of TEXTS) {
    if (quoted(fields[name])) parts.push(`${name}:${quoted(fields[name])}`);
  }
  if (fields.attachment) parts.push('has:attachment');
  for (const name of MARKS) if (fields[name]) parts.push(`is:${name}`);
  return parts.filter(Boolean).join(' ');
}

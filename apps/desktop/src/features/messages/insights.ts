/** Dates and requests that are written in a message, found by fixed rules and without a service. */
export interface Insights {
  dates: { text: string; at: number }[];
  requests: string[];
}

const MONTHS = [
  'january',
  'february',
  'march',
  'april',
  'may',
  'june',
  'july',
  'august',
  'september',
  'october',
  'november',
  'december',
];
const DAYS = ['sunday', 'monday', 'tuesday', 'wednesday', 'thursday', 'friday', 'saturday'];

const MONTH = '(jan|feb|mar|apr|may|jun|jul|aug|sep|sept|oct|nov|dec)[a-z]*\\.?';
const TIME =
  '(?:,?\\s+(?:at\\s+)?(?:(\\d{1,2})[:.](\\d{2})(?:\\s*(am|pm))?|(\\d{1,2})\\s*(am|pm))\\b)?';
const DATE = new RegExp(
  [
    '\\b(?:(\\d{4})-(\\d{2})-(\\d{2})',
    `(\\d{1,2})(?:st|nd|rd|th)?\\s+(?:of\\s+)?${MONTH}(?:,?\\s+(\\d{4}))?`,
    `${MONTH}\\s+(\\d{1,2})(?:st|nd|rd|th)?\\b(?:,?\\s+(\\d{4}))?`,
    `(today|tomorrow|(?:next\\s+|on\\s+|by\\s+)(?:${DAYS.join('|')})))${TIME}`,
  ].join('|'),
  'gi',
);

const REQUEST =
  /\b(?:please|could you|can you|would you|will you|need you to|make sure|don['’]t forget|let me know|deadline|due (?:by|on))\b/i;

/** Reads the sender's words only, not the messages they quote. */
export function findInsights(text: string, writtenAt: number): Insights {
  const own = text
    .split('\n')
    .filter((line) => !line.startsWith('>'))
    .join('\n')
    .split(/^(?:On .{5,200} wrote:|-{3,}\s*(?:Original|Forwarded) message.*)$/im)[0]!
    .slice(0, 20_000);
  return { dates: findDates(own, new Date(writtenAt)), requests: findRequests(own) };
}

function findRequests(text: string): string[] {
  const sentences = text
    .split(/(?<=[.!?])\s+|\n{2,}/)
    .map((sentence) => sentence.replace(/\s+/g, ' ').trim());
  const found = sentences.filter(
    (sentence) => sentence.length > 8 && sentence.length <= 240 && REQUEST.test(sentence),
  );
  return [...new Set(found)].slice(0, 5);
}

function findDates(text: string, written: Date): Insights['dates'] {
  const found = new Map<number, string>();
  for (const match of text.matchAll(DATE)) {
    const at = momentOf(match, written);
    if (at !== null && at >= written.getTime() && !found.has(at)) {
      found.set(
        at,
        match[0]
          .replace(/\s+/g, ' ')
          .replace(/^(?:on|by)\s+/i, '')
          .trim(),
      );
    }
    if (found.size === 6) break;
  }
  return [...found].map(([at, text]) => ({ at, text })).toSorted((a, b) => a.at - b.at);
}

function momentOf(match: RegExpMatchArray, written: Date): number | null {
  const [, isoYear, isoMonth, isoDay, day1, month1, year1, month2, day2, year2, word] = match;
  const [hour, minute, half, hour12, half12] = match.slice(11);
  let [year, month, day] = [written.getFullYear(), written.getMonth(), written.getDate()];
  if (isoYear) [year, month, day] = [Number(isoYear), Number(isoMonth) - 1, Number(isoDay)];
  else if (word) {
    const name = word.toLowerCase().replace(/^(?:next|on|by)\s+/, '');
    if (name === 'tomorrow') day += 1;
    else if (name !== 'today') day += (DAYS.indexOf(name) - written.getDay() + 7) % 7 || 7;
  } else {
    const named = (month1 ?? month2 ?? '').slice(0, 3).toLowerCase();
    month = MONTHS.findIndex((name) => name.startsWith(named));
    day = Number(day1 ?? day2);
    const given = year1 ?? year2;
    if (given) year = Number(given);
    // Without a year the next such day is meant.
    else if (new Date(year, month, day, 23, 59) < written) year += 1;
  }
  let hours = Number(hour ?? hour12 ?? 9);
  const part = (half ?? half12)?.toLowerCase();
  if (part === 'pm' && hours < 12) hours += 12;
  if (part === 'am' && hours === 12) hours = 0;
  if (hours > 23 || Number(minute ?? 0) > 59) return null;
  const date = new Date(year, month, day, hours, Number(minute ?? 0));
  // Rejects days that do not exist, such as 31 February.
  if (!word && (date.getMonth() !== month || date.getDate() !== day)) return null;
  return date.getTime();
}

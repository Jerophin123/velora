export interface TimeChoice {
  label: string;
  at: Date;
}

const at = (now: Date, days: number, hour: number) =>
  new Date(now.getFullYear(), now.getMonth(), now.getDate() + days, hour);

/** Suggested moments for snoozing or sending later. Always in the future. */
export function timeChoices(now: Date): TimeChoice[] {
  const choices: TimeChoice[] = [];
  if (now.getHours() < 18) {
    const later = new Date(now.getTime() + 3 * 3_600_000);
    later.setMinutes(0, 0, 0);
    choices.push({ label: 'Later today', at: later });
  }
  choices.push({ label: 'Tomorrow morning', at: at(now, 1, 8) });
  const day = now.getDay();
  // On Friday the weekend is tomorrow, which is already in the list.
  if (day >= 1 && day <= 4) choices.push({ label: 'This weekend', at: at(now, 6 - day, 9) });
  const untilMonday = (8 - day) % 7 || 7;
  if (untilMonday > 1) choices.push({ label: 'Next week', at: at(now, untilMonday, 8) });
  return choices;
}

/** Suggested moments for a reminder about an answer. */
export function followUpChoices(now: Date): TimeChoice[] {
  return [
    { label: 'Tomorrow', at: at(now, 1, 9) },
    { label: 'In three days', at: at(now, 3, 9) },
    { label: 'In a week', at: at(now, 7, 9) },
    { label: 'In two weeks', at: at(now, 14, 9) },
  ];
}

/** A value for `<input type="datetime-local">`, which has no time zone. */
export function localInput(date: Date): string {
  const two = (value: number) => String(value).padStart(2, '0');
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}T${two(date.getHours())}:${two(date.getMinutes())}`;
}

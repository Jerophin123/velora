import { readAnswer, trimmed } from '@/features/chat/protocol';
import { dayStarts, scaleTop } from '@/features/home/days';
import type { ChatTurn } from '@/types/generated/ChatTurn';
import { describe, expect, it, vi } from 'vitest';
import { parseAddresses } from '@/features/compose/addresses';
import { Autosave } from '@/features/compose/autosave';
import { replaceSignature } from '@/features/compose/text';
import { splitQuotes } from '@/features/messages/MessageBody';
import { dayGroup, fileSize, shortTime } from '@/lib/utilities/format';
import { localInput, timeChoices } from '@/lib/utilities/times';
import { clampListWidth } from '@/lib/validation/settings';

const now = new Date(2026, 2, 10, 9, 0);

describe('dates', () => {
  it('groups by calendar day rather than elapsed hours', () => {
    expect(dayGroup(new Date(2026, 2, 10, 0, 5), now)).toBe('Today');
    expect(dayGroup(new Date(2026, 2, 9, 23, 55), now)).toBe('Yesterday');
    expect(dayGroup(new Date(2026, 2, 4, 12), now)).toBe('This week');
    expect(dayGroup(new Date(2026, 2, 3, 12), now)).toBe('Earlier');
  });

  it('adds the year only when it differs', () => {
    expect(shortTime(new Date(2026, 0, 5), now, 'en-GB')).toBe('5 Jan');
    expect(shortTime(new Date(2025, 0, 5), now, 'en-GB')).toBe('5 Jan 2025');
  });

  it('only suggests moments in the future, on every day and at every hour', () => {
    for (let hour = 0; hour < 24 * 14; hour += 1) {
      const moment = new Date(2026, 2, 1, hour, 59);
      const choices = timeChoices(moment);
      expect(choices.length).toBeGreaterThanOrEqual(1);
      for (const choice of choices) expect(choice.at.getTime()).toBeGreaterThan(moment.getTime());
      expect(new Set(choices.map((choice) => choice.at.getTime())).size).toBe(choices.length);
      const next = choices.find((choice) => choice.label === 'Next week');
      if (next) expect(next.at.getDay()).toBe(1);
    }
    expect(localInput(now)).toBe('2026-03-10T09:00');
  });
});

it('formats file sizes without rounding up to 1000', () => {
  expect(fileSize(999)).toBe('999 B');
  expect(fileSize(48_200)).toBe('48 kB');
  expect(fileSize(999_900)).toBe('1.0 MB');
});

it('clamps the list width to what Rust accepts', () => {
  expect([0, 400.4, 9999].map(clampListWidth)).toEqual([280, 400, 640]);
});

it('reads typed and pasted recipients', () => {
  expect(
    parseAddresses('"Lee, Ann" <ann@example.org>; sam@example.org,\nBob <b@example.org>'),
  ).toEqual([
    { name: 'Lee, Ann', email: 'ann@example.org' },
    { name: '', email: 'sam@example.org' },
    { name: 'Bob', email: 'b@example.org' },
  ]);
});

it('separates quoted text', () => {
  expect(splitQuotes('Hi\n> one\n> two\nBye').map((block) => [block.quoted, block.text])).toEqual([
    [false, 'Hi'],
    [true, 'one\ntwo'],
    [false, 'Bye'],
  ]);
});

it('exchanges a signature but leaves changed ones alone', () => {
  const html = '<p>Hello</p><p>Ann &amp; Co</p>';
  expect(replaceSignature(html, 'Ann & Co', 'Ann $&')).toBe('<p>Hello</p><p>Ann $&amp;</p>');
  expect(replaceSignature('<p>Hello</p>', 'Ann & Co', 'Ann')).toBe('<p>Hello</p>');
  expect(replaceSignature('<p></p>', '', 'Ann')).toBe('<p></p><p></p><p>Ann</p>');
});

describe('autosave', () => {
  it('saves the latest text, one request at a time', async () => {
    const saved: string[] = [];
    let finish = () => undefined as void;
    const autosave = new Autosave<string>(
      (text) =>
        new Promise<void>((resolve) => {
          saved.push(text);
          finish = resolve;
        }),
      () => undefined,
    );
    autosave.schedule('a');
    const first = autosave.flush();
    await Promise.resolve();
    autosave.schedule('b');
    autosave.schedule('c');
    const second = autosave.flush();
    await vi.waitFor(() => expect(saved).toEqual(['a']));
    finish();
    await first;
    await vi.waitFor(() => expect(saved).toEqual(['a', 'c']));
    finish();
    expect(await second).toBe(true);
  });

  it('keeps text that could not be saved and tries again', async () => {
    const states: string[] = [];
    let broken = true;
    const save = vi.fn(() => (broken ? Promise.reject(new Error('full')) : Promise.resolve()));
    const autosave = new Autosave<string>(save, (state) => states.push(state));
    autosave.schedule('a');
    expect(await autosave.flush()).toBe(false);
    broken = false;
    expect(await autosave.flush()).toBe(true);
    expect(save.mock.calls).toEqual([['a'], ['a']]);
    expect(states).toEqual(['waiting', 'failed', 'saved']);
  });
});

describe('answers of the assistant', () => {
  it('reads JSON, also inside other text, and takes plain text as it is', () => {
    const step = { use: 'find_mail', with: { query: 'a {b}' } };
    const json = JSON.stringify({ say: 'Looking “}”', do: [step] });
    const read = { say: 'Looking “}”', steps: [step], broken: false };
    expect(readAnswer(json)).toEqual(read);
    expect(readAnswer(`\`\`\`json\n${json}\n\`\`\``)).toEqual(read);
    expect(readAnswer(`<think>{"say": 1}</think>Sure.\n${json} Bye`)).toEqual(read);
    expect(readAnswer('Use {name} here.').say).toBe('Use {name} here.');
    expect(readAnswer('{"say": "cut off').broken).toBe(true);
    expect(readAnswer('{"do": [{"use": "check_mail"}]}').steps).toEqual([
      { use: 'check_mail', with: {} },
    ]);
  });

  it('leaves out old results first when it grows long', () => {
    const turn = (role: ChatTurn['role'], text: string) => ({ role, text });
    const turns = [
      turn('person', 'first'),
      turn('assistant', 'x'),
      turn('data', 'd'.repeat(500)),
      turn('assistant', 'y'),
      turn('data', 'new'),
    ];
    expect(trimmed(turns, 1000)).toEqual(turns);
    const short = trimmed(turns, 200);
    expect(short).toHaveLength(5);
    expect(short[2]?.text).toContain('Left out');
    expect(trimmed(turns, 12).at(0)?.role).not.toBe('assistant');
  });
});

describe('charts', () => {
  it('knows the local days and round scales', () => {
    const days = dayStarts(new Date(2026, 2, 2, 15), 3);
    expect(days.map((at) => new Date(at).getDate())).toEqual([28, 1, 2, 3]);
    expect([0, 3, 7, 11, 55, 140, 999].map(scaleTop)).toEqual([2, 4, 8, 20, 60, 200, 1000]);
  });
});

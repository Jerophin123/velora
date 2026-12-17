import { z } from 'zod';
import type { ChatTurn } from '@/types/generated/ChatTurn';

const answerSchema = z.object({
  say: z.string().nullish(),
  do: z
    .array(z.object({ use: z.string(), with: z.record(z.string(), z.unknown()).nullish() }))
    .nullish(),
});

export interface Step {
  use: string;
  with: Record<string, unknown>;
}
export interface Answer {
  say: string;
  steps: Step[];
  /** The answer was meant to be JSON and is not. */
  broken: boolean;
}

/** The first complete object in a text, with braces inside strings left alone. */
function firstObject(text: string): string {
  const start = text.indexOf('{');
  let depth = 0;
  let quoted = false;
  for (let at = start; at !== -1 && at < text.length; at += 1) {
    const char = text[at];
    if (quoted) {
      if (char === '\\') at += 1;
      else if (char === '"') quoted = false;
    } else if (char === '"') quoted = true;
    else if (char === '{') depth += 1;
    else if (char === '}' && (depth -= 1) === 0) return text.slice(start, at + 1);
  }
  return '';
}

/** Reads an answer. Models do not always keep to the form, and plain text is an answer as well. */
export function readAnswer(text: string): Answer {
  const clean = text.replace(/<think>[\s\S]*?<\/think>/g, '').trim();
  // Braces can also be part of a sentence, so only what looks like an answer has to be one.
  const meant = /^(?:```\w*\s*)?\{/.test(clean) || /\{\s*"(?:say|do)"\s*:/.test(clean);
  if (!meant) return { say: clean, steps: [], broken: false };
  try {
    const { say, do: steps } = answerSchema.parse(JSON.parse(firstObject(clean)));
    return {
      say: say?.trim() ?? '',
      steps: (steps ?? []).map((step) => ({ use: step.use, with: step.with ?? {} })),
      broken: false,
    };
  } catch {
    return { say: '', steps: [], broken: true };
  }
}

/** Below what the core accepts in one question, because it adds marks of its own. */
const ROOM = 90_000;
const sizeOf = (text: string) => new TextEncoder().encode(text).length;

/** Leaves out old results first when a conversation grows long, then the oldest turns. */
export function trimmed(turns: ChatTurn[], room = ROOM): ChatTurn[] {
  const kept = [...turns];
  let size = kept.reduce((sum, turn) => sum + sizeOf(turn.text), 0);
  for (let index = 0; index < kept.length - 2 && size > room; index += 1) {
    const turn = kept[index]!;
    if (turn.role !== 'data') continue;
    const short = { role: 'data', text: '[Left out, because the conversation is long.]' } as const;
    size -= sizeOf(turn.text) - sizeOf(short.text);
    kept[index] = short;
  }
  while (size > room && kept.length > 2) size -= sizeOf(kept.shift()!.text);
  // What is sent has to begin with the person.
  while (kept[0]?.role === 'assistant') kept.shift();
  return kept;
}

import type { QueryClient } from '@tanstack/react-query';
import { z } from 'zod';
import { call } from '@/lib/tauri/bridge';
import type { SettingsPatch } from '@/types/generated/SettingsPatch';
import type { Outcome, Proposal } from './chatStore';

/** One thing the assistant can do, with how it is described to the assistant. */
interface AbilityOf<Schema extends z.ZodType> {
  what: string;
  /** The parameters, as the assistant reads them. */
  takes: string;
  schema: Schema;
  /** For what only looks at mail, changes the screen or prepares a draft. */
  run?: (input: z.output<Schema>, client: QueryClient) => Promise<Outcome>;
  /**
   * For everything that changes mail, sends it or changes how VELORA treats it. Shows the person a
   * card and does nothing by itself.
   */
  propose?: (input: z.output<Schema>, client: QueryClient) => Promise<Proposal>;
}
export interface Ability {
  what: string;
  takes: string;
  schema: z.ZodType;
  run?: (input: never, client: QueryClient) => Promise<Outcome>;
  propose?: (input: never, client: QueryClient) => Promise<Proposal>;
}

/** Checks that the functions take what the schema gives. */
export const ability = <Schema extends z.ZodType>(it: AbilityOf<Schema>): Ability => it;

export const text = z.string().trim();
/** Models write one value where a list is expected. */
export const list = z.union([text.transform((one) => [one]), z.array(text)]);
export const some = list.pipe(z.array(text).min(1).max(100));

export const two = (value: number) => String(value).padStart(2, '0');

/** Stores settings and shows them at once. Values that are `undefined` are not part of a change. */
export async function saveSettings(client: QueryClient, change: object) {
  const named = Object.entries(change).filter(([, value]) => value !== undefined);
  const patch = Object.fromEntries(named) as SettingsPatch;
  client.setQueryData(['settings'], await call('settings_update', { patch }));
}

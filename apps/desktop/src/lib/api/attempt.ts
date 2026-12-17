import { useToasts } from '@/stores/toasts';

export const messageOf = (error: unknown) =>
  error instanceof Error ? error.message : 'Something went wrong.';

/**
 * Waits for something the person asked for. A failure is shown to them, and the result is then
 * `undefined`.
 */
export async function attempt<T>(work: Promise<T>): Promise<T | undefined> {
  try {
    return await work;
  } catch (error) {
    useToasts.getState().show(messageOf(error), { tone: 'danger' });
    return undefined;
  }
}

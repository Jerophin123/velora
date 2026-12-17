import { emit } from '@tauri-apps/api/event';
import { screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { beforeEach, expect, it } from 'vitest';
import { failure, fakeCore } from './fakeCore';
import { resetStores, start } from './start';

beforeEach(resetStores);

const panel = async () => within(await screen.findByRole('dialog', { name: 'New message' }));

async function write(user: UserEvent) {
  await user.keyboard('c');
  const dialog = await panel();
  await user.type(await dialog.findByLabelText('To'), 'sam@example.org,');
  await user.type(dialog.getByLabelText('Subject'), 'Hello');
  return dialog;
}

it('saves while writing and keeps the draft when closed', async () => {
  const core = fakeCore();
  const user = await start();
  await write(user);
  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  expect(core.world.drafts[0]?.content).toMatchObject({
    subject: 'Hello',
    to: [{ name: '', email: 'sam@example.org' }],
  });
  await user.click(screen.getByRole('button', { name: 'Drafts' }));
  await user.click(await screen.findByRole('button', { name: /Hello/ }));
  expect(await (await panel()).findByLabelText('Subject')).toHaveValue('Hello');
});

it('leaves nothing behind when nothing was written', async () => {
  const core = fakeCore();
  const user = await start();
  await user.keyboard('c');
  await (await panel()).findByLabelText('To');
  await user.keyboard('{Escape}');
  await waitFor(() => expect(core.world.drafts).toHaveLength(0));
});

it('sends after a pause in which it can be undone', async () => {
  const core = fakeCore();
  const user = await start();
  const dialog = await write(user);
  const before = Date.now();
  await user.click(dialog.getByRole('button', { name: 'Send' }));
  await waitFor(() => expect(core.world.drafts[0]?.state).toBe('queued'));
  expect(core.world.drafts[0]?.sendAt).toBeGreaterThanOrEqual(before + 8000);
  // What was typed last is part of what is sent.
  expect(core.world.drafts[0]?.content.subject).toBe('Hello');
  await user.click(await screen.findByRole('button', { name: 'Undo' }));
  expect(await (await panel()).findByLabelText('Subject')).toHaveValue('Hello');
  expect(core.world.drafts[0]?.state).toBe('editing');
});

it('keeps the message open and says why when it cannot be sent', async () => {
  fakeCore({
    handlers: {
      draft_send: () => {
        // eslint-disable-next-line @typescript-eslint/only-throw-error -- the shape Rust sends
        throw failure('validation', 'Please add a recipient.');
      },
    },
  });
  const user = await start();
  await user.keyboard('c');
  const dialog = await panel();
  await user.click(await dialog.findByRole('button', { name: 'Send' }));
  expect(await dialog.findByRole('alert')).toHaveTextContent('Please add a recipient.');
});

it('replies in a panel of its own and never loses the first message', async () => {
  const core = fakeCore();
  const user = await start();
  await user.keyboard('j');
  await screen.findByRole('article');
  await write(user);
  await user.click(screen.getByRole('button', { name: 'Reply' }));
  await waitFor(() => expect(screen.getByDisplayValue('Re: Subject m1')).toBeVisible());
  expect(core.world.drafts.map((draft) => draft.content.subject)).toContain('Hello');
});

it('shows what was not sent and why', async () => {
  const core = fakeCore();
  const user = await start();
  await write(user);
  await user.keyboard('{Escape}');
  await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  const draft = core.world.drafts[0]!;
  core.world.drafts = [{ ...draft, state: 'failed', error: 'The recipient was refused.' }];
  await emit('core:event', { version: 2, event: { type: 'outboxChanged' } });
  await user.click(await screen.findByRole('button', { name: 'Drafts, 1 not sent' }));
  expect(await screen.findByText(/The recipient was refused/)).toBeVisible();
  await user.click(screen.getByRole('button', { name: 'Send again' }));
  await waitFor(() => expect(core.world.drafts[0]?.state).toBe('queued'));
});

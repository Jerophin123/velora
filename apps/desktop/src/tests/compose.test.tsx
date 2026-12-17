import { emit } from '@tauri-apps/api/event';
import { act, screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { beforeEach, expect, it } from 'vitest';
import { useNavigation } from '@/app/router/navigation';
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

const answer = async () => within(await screen.findByRole('region', { name: 'Your answer' }));

async function reply(user: UserEvent) {
  await user.keyboard('j');
  const message = within(await screen.findByRole('article'));
  await user.click(await message.findByRole('button', { name: 'Reply' }));
  const below = await answer();
  await below.findByRole('textbox', { name: 'Message' });
  return below;
}

it('answers below the message and never loses the first draft', async () => {
  const core = fakeCore();
  const user = await start();
  await user.keyboard('j');
  await screen.findByRole('article');
  await write(user);
  await user.click(screen.getByRole('button', { name: 'Reply' }));
  const below = await answer();
  expect(await below.findByRole('heading', { name: 'Reply' })).toBeVisible();
  expect(screen.getByRole('article')).toContainElement(
    screen.getByRole('region', { name: 'Your answer' }),
  );
  await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());
  expect(core.world.drafts.map((draft) => draft.content.subject)).toContain('Hello');
  expect(screen.getByRole('button', { name: 'Continue “Hello”' })).toBeVisible();
});

it('keeps an answer with its message when another one is opened', async () => {
  const core = fakeCore();
  const user = await start();
  const below = await reply(user);
  await user.click(below.getByRole('button', { name: 'Formatting' }));
  await user.type(below.getByRole('textbox', { name: 'Message' }), 'See you there');
  act(() => useNavigation.getState().openMessage('m2'));
  await waitFor(() => expect(core.world.drafts[0]?.content.text).toContain('See you there'));
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(screen.queryByRole('list', { name: 'Open drafts' })).not.toBeInTheDocument();
  act(() => useNavigation.getState().openMessage('m1'));
  await user.click(await screen.findByRole('button', { name: 'Continue writing' }));
  const text = await (await answer()).findByRole('textbox', { name: 'Message' });
  expect(text).toHaveValue(core.world.drafts[0]?.content.text);
});

it('moves an answer into a window without losing a word', async () => {
  fakeCore();
  const user = await start();
  const below = await reply(user);
  await user.click(below.getByRole('button', { name: 'Formatting' }));
  await user.type(below.getByRole('textbox', { name: 'Message' }), 'Half a sen');
  await user.click(below.getByRole('button', { name: 'Open in a window' }));
  const dialog = await panel();
  expect(dialog.getByRole('textbox', { name: 'Message' })).toHaveValue('Half a sen');
  expect(dialog.getByLabelText('Subject')).toHaveValue('Re: Subject m1');
  expect(screen.queryByRole('region', { name: 'Your answer' })).not.toBeInTheDocument();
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

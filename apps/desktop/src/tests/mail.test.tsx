import { emit } from '@tauri-apps/api/event';
import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, describe, expect, it } from 'vitest';
import { DEFAULT_SETTINGS, fakeCore, message, WORK } from './fakeCore';
import { viewport } from './setup';
import { openedSubject, resetStores, start } from './start';

beforeEach(resetStores);

const row = (name: RegExp) => screen.getByRole('option', { name });

describe('reading', () => {
  it('marks an opened message as read', async () => {
    const core = fakeCore();
    const user = await start();
    await user.click(row(/Subject m1/));
    expect(await openedSubject()).toBe('Subject m1');
    expect(await screen.findByText('Text of m1')).toBeVisible();
    await waitFor(() => expect(core.world.messages[0]?.read).toBe(true));
  });

  it('can be read and archived from the keyboard, with undo', async () => {
    fakeCore();
    const user = await start();
    await user.keyboard('j');
    expect(await openedSubject()).toBe('Subject m1');
    await user.keyboard('e');
    await waitFor(async () => expect(await openedSubject()).toBe('Subject m2'));
    expect(screen.queryByRole('option', { name: /Subject m1/ })).not.toBeInTheDocument();
    await user.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(await screen.findByRole('option', { name: /Subject m1/ })).toBeVisible();
  });

  it('does not treat typing in search as shortcuts', async () => {
    fakeCore();
    const user = await start();
    await user.keyboard('/');
    await user.keyboard('text of m3');
    expect(screen.getByRole('searchbox')).toHaveValue('text of m3');
    await waitFor(() => expect(screen.getAllByRole('option')).toHaveLength(1));
    expect(screen.queryByRole('article')).not.toBeInTheDocument();
  });

  it('keeps an opened message in the unread filter', async () => {
    const core = fakeCore();
    const user = await start();
    await user.click(screen.getByRole('radio', { name: 'Unread' }));
    await user.click(await screen.findByRole('option', { name: /Subject m2/ }));
    await waitFor(() => expect(core.calls('messages_list').length).toBeGreaterThan(2));
    expect(await screen.findByRole('option', { name: /Subject m2/ })).toBeVisible();
    await user.click(row(/Subject m3/));
    await waitFor(() =>
      expect(screen.queryByRole('option', { name: /Subject m2/ })).not.toBeInTheDocument(),
    );
  });

  it('shows one panel at a time in a narrow window', async () => {
    viewport.width = 700;
    fakeCore();
    const user = await start();
    await user.click(row(/Subject m1/));
    await screen.findByRole('article');
    expect(screen.queryByRole('listbox')).not.toBeInTheDocument();
    await user.click(screen.getByRole('button', { name: 'Back to list' }));
    expect(screen.getByRole('listbox')).toBeVisible();
  });

  it('shows new mail when the core announces it', async () => {
    const core = fakeCore();
    await start();
    core.world.messages = [message('m0'), ...core.world.messages];
    await emit('core:event', { version: 2, event: { type: 'mailChanged', changes: ['added'] } });
    expect(await screen.findByRole('option', { name: /Subject m0/ })).toBeVisible();
  });

  it('says when an account needs attention', async () => {
    fakeCore({
      accounts: [{ ...WORK, status: { state: 'needsAuth', message: 'The password is wrong.' } }],
    });
    const user = await start();
    const notice = within(screen.getByRole('alert'));
    await user.click(notice.getByRole('button', { name: 'Sign in' }));
    expect(await screen.findByRole('heading', { name: 'Accounts', level: 1 })).toBeVisible();
    expect(screen.getByText(/The password is wrong/)).toBeVisible();
  });
});

describe('several messages', () => {
  it('are selected with the keyboard or mouse and changed together', async () => {
    const core = fakeCore();
    const user = await start();
    fireEvent.click(row(/Subject m1/), { ctrlKey: true });
    fireEvent.click(row(/Subject m3/), { shiftKey: true });
    expect(screen.getByText('3 selected')).toBeVisible();
    fireEvent.click(row(/Subject m2/), { ctrlKey: true });
    expect(screen.getByText('2 selected')).toBeVisible();
    const bar = within(screen.getByRole('toolbar', { name: 'Actions on the selection' }));
    await user.click(bar.getByRole('button', { name: 'Move to trash' }));
    await waitFor(() => expect(screen.getAllByRole('option')).toHaveLength(1));
    expect(core.calls('messages_act')).toEqual([
      { ids: ['m1', 'm3'], action: { type: 'trash' }, from: null },
    ]);
  });

  it('are only deleted for good after a question', async () => {
    const core = fakeCore({ messages: [message('m1', { mailboxIds: ['trash'] }), message('m2')] });
    const user = await start();
    await user.click(screen.getByRole('button', { name: 'Trash' }));
    await user.click(await screen.findByRole('option', { name: /Subject m1/ }));
    await user.click(await screen.findByRole('button', { name: 'Delete forever' }));
    expect(core.world.messages).toHaveLength(2);
    const dialog = within(screen.getByRole('dialog', { name: /Delete 1 message forever/ }));
    const button = dialog.getByRole('button', { name: 'Delete forever' });
    // A click, or letting go early, deletes nothing.
    await user.click(button);
    expect(dialog.getByText('Keep holding until it is full.')).toBeVisible();
    button.focus();
    await user.keyboard('{Enter>}');
    await waitFor(() => expect(dialog.queryByText('Cancel')).not.toBeInTheDocument(), {
      timeout: 2000,
    });
    await user.keyboard('{/Enter}');
    await waitFor(() => expect(core.world.messages).toHaveLength(1));
  });

  it('can be moved and snoozed through menus', async () => {
    const core = fakeCore();
    const user = await start();
    await user.keyboard('j');
    await screen.findByRole('article');
    await user.keyboard('v');
    await user.click(await screen.findByRole('menuitem', { name: 'Projects' }));
    await waitFor(() => expect(core.world.messages[0]?.mailboxIds).toEqual(['projects']));
    await user.keyboard('b');
    await user.click(await screen.findByRole('menuitem', { name: /^Tomorrow morning/ }));
    await waitFor(() => {
      const action = core.calls('messages_act').at(-1)?.action;
      expect(action?.type === 'snooze' && (action.until ?? 0) > Date.now()).toBe(true);
    });
  });
});

describe('untrusted content', () => {
  it('is shown in a frame without scripts, with remote images blocked', async () => {
    const core = fakeCore({
      messages: [message('m1', { hasHtml: true, hasRemoteContent: true })],
    });
    const user = await start();
    await user.click(row(/Subject m1/));
    const frame = () => screen.getByTitle('Message text');
    await screen.findByTitle('Message text');
    expect(frame().getAttribute('sandbox')).toBe('allow-popups allow-popups-to-escape-sandbox');
    expect(frame().getAttribute('src')).not.toContain('images');
    await user.click(screen.getByRole('button', { name: 'Show images' }));
    expect(frame().getAttribute('src')).toContain('images=1');
    expect(core.calls('sender_trust')).toEqual([]);
  });

  it('follows the theme, unless one message is asked to be light or dark', async () => {
    const settings = { ...DEFAULT_SETTINGS, theme: 'dark' } as const;
    fakeCore({ settings, messages: [message('m1', { hasHtml: true })] });
    const user = await start();
    await user.click(row(/Subject m1/));
    const frame = await screen.findByTitle('Message text');
    expect(frame.getAttribute('src')).toContain('dark=1');
    const bar = within(screen.getByRole('toolbar', { name: 'Message actions' }));
    await user.click(bar.getByRole('button', { name: 'Show this message light' }));
    expect(screen.getByTitle('Message text').getAttribute('src')).not.toContain('dark');
    await user.click(bar.getByRole('button', { name: 'Show this message dark' }));
    expect(screen.getByTitle('Message text').getAttribute('src')).toContain('dark=1');
  });

  it('shows a single message dark in the light theme', async () => {
    fakeCore({ messages: [message('m1', { hasHtml: true })] });
    const user = await start();
    await user.click(row(/Subject m1/));
    const frame = await screen.findByTitle('Message text');
    expect(frame.getAttribute('src')).not.toContain('dark');
    const bar = within(screen.getByRole('toolbar', { name: 'Message actions' }));
    await user.click(bar.getByRole('button', { name: 'Show this message dark' }));
    expect(screen.getByTitle('Message text').getAttribute('src')).toContain('dark=1');
  });

  it('says so when there are only images, and while it downloads', async () => {
    fakeCore({
      messages: [
        message('m1', { hasHtml: true, hasRemoteContent: true, preview: '', text: '' }),
        message('m2', { body: 'missing' }),
      ],
      handlers: { message_fetch: () => new Promise(() => undefined) },
    });
    const user = await start();
    await user.click(row(/Subject m1/));
    expect(await screen.findByText('This message consists of images')).toBeVisible();
    await user.click(row(/Subject m2/));
    expect(await screen.findByText('Downloading this message…')).toBeVisible();
  });

  it('never claims more about a signature than is known', async () => {
    const reason = 'The key belongs to someone else.';
    const crypto = {
      kind: 'openPgp',
      encrypted: false,
      decryptionError: null,
      signature: { state: 'untrusted', signer: 'Mallory', reason },
    } as const;
    fakeCore({ messages: [message('m1', { crypto })] });
    const user = await start();
    await user.click(row(/Subject m1/));
    expect(await screen.findByRole('alert')).toHaveTextContent('does not prove who sent this');
  });
});

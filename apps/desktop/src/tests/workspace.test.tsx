import { emit } from '@tauri-apps/api/event';
import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { AssistantStatus } from '@/types/generated/AssistantStatus';
import type { AttachmentEntry } from '@/types/generated/AttachmentEntry';
import type { Newsletter } from '@/types/generated/Newsletter';
import type { Rule } from '@/types/generated/Rule';
import { DEFAULT_SETTINGS, fakeCore, message, WORK } from './fakeCore';
import { openedSubject, resetStores, start } from './start';

beforeEach(resetStores);

const HOUR = 3_600_000;
const go = (user: UserEvent, name: string | RegExp) =>
  user.click(
    within(screen.getByRole('navigation', { name: 'Main' })).getByRole('button', { name }),
  );

describe('Command Centre', () => {
  it('shows stored mail that needs attention and opens it in its list', async () => {
    const core = fakeCore({
      messages: [message('m1', { priority: true }), message('m2', { read: true })],
    });
    const user = await start();
    await user.keyboard('h');
    await user.keyboard('1');
    const important = within(await screen.findByRole('region', { name: 'Important and unread' }));
    expect(await important.findByText('Subject m1')).toBeVisible();
    expect(important.queryByText('Subject m2')).not.toBeInTheDocument();
    const scheduled = screen.getByRole('region', { name: 'Scheduled' });
    expect(scheduled).toHaveTextContent('No message is waiting to be sent.');
    await user.click(important.getByText('Subject m1'));
    expect(await openedSubject()).toBe('Subject m1');
    expect(screen.getByRole('listbox', { name: 'Priority' })).toBeVisible();
    await waitFor(() => expect(core.world.messages[0]?.read).toBe(true));
  });

  it('can be rearranged, and keeps the order', async () => {
    const core = fakeCore();
    const user = await start();
    await user.keyboard('1');
    await user.click(await screen.findByRole('button', { name: 'Arrange' }));
    await user.click(screen.getByRole('button', { name: 'Move Recent messages up' }));
    await user.click(screen.getByRole('switch', { name: 'Waiting for you' }));
    await waitFor(() =>
      expect(core.world.settings.homeSections.slice(2, 5)).toEqual([
        'priority',
        'recent',
        'followUps',
      ]),
    );
    expect(screen.queryByRole('region', { name: 'Waiting for you' })).not.toBeInTheDocument();
  });
});

it('sets, moves and completes a reminder', async () => {
  const core = fakeCore();
  const user = await start();
  await user.keyboard('j');
  await screen.findByRole('article');
  await user.keyboard('h');
  await user.click(await screen.findByRole('menuitem', { name: /^In three days/ }));
  await waitFor(() => expect(core.world.followUps).toHaveLength(1));
  expect(core.world.followUps[0]).toMatchObject({ messageId: 'm1', kind: 'respond' });
  const first = core.world.followUps[0]!.dueAt;

  // Time passes, and the core says so.
  core.world.followUps = [{ ...core.world.followUps[0]!, dueAt: Date.now() - 2 * HOUR }];
  await emit('core:event', { version: 2, event: { type: 'followUpsChanged' } });
  await user.click(await screen.findByRole('button', { name: 'Follow-ups, 1 due' }));
  const waiting = await screen.findByRole('button', { name: 'Mark as done' });
  expect(first).toBeGreaterThan(Date.now());
  await user.click(waiting);
  expect(await screen.findByText('Completed (1)')).toBeVisible();
  expect(core.world.followUps[0]?.state).toBe('done');
});

describe('smart inbox', () => {
  it('shows kinds of mail without moving anything, and explains them', async () => {
    const core = fakeCore({
      messages: [message('m1'), message('m2', { category: 'work' })],
      preferences: [{ email: 'sam@example.org', category: null, priority: true, notSpam: false }],
    });
    const user = await start();
    const kinds = within(screen.getByRole('group', { name: 'Kinds of mail' }));
    await user.click(kinds.getByRole('button', { name: 'Work, 1 unread' }));
    await waitFor(() => expect(screen.getAllByRole('option')).toHaveLength(1));
    await user.click(screen.getByRole('option', { name: /Subject m2/ }));
    await user.click(await screen.findByRole('button', { name: 'Work', expanded: false }));
    const menu = within(screen.getByRole('menu'));
    expect(menu.getByText('Written by a person.')).toBeVisible();
    await user.click(menu.getByRole('menuitemcheckbox', { name: 'Travel' }));
    // The earlier choice about priority stays.
    await waitFor(() =>
      expect(core.world.preferences).toEqual([
        { email: 'sam@example.org', category: 'travel', priority: true, notSpam: false },
      ]),
    );
    expect(core.calls('messages_act').filter(({ action }) => action.type !== 'read')).toEqual([]);
  });

  it('shows what looks like spam, why, and takes a correction', async () => {
    const core = fakeCore({
      messages: [
        message('m1'),
        message('m2', { category: 'spam', categoryReason: 'It is odd.', unsubscribes: true }),
      ],
    });
    const user = await start();
    await go(user, 'Spam');
    await user.click(await screen.findByRole('button', { name: 'Show' }));
    await user.click(await screen.findByRole('option', { name: /Subject m2/ }));
    const notice = within((await screen.findByText(/It is odd\./)).closest('[role=alert]')!);
    expect(screen.queryByRole('button', { name: /Unsubscribe/ })).not.toBeInTheDocument();
    await user.click(notice.getByRole('button', { name: 'Not spam' }));
    await waitFor(() =>
      expect(core.world.preferences).toEqual([
        { email: 'sam@example.org', category: null, priority: null, notSpam: true },
      ]),
    );
    expect(core.calls('messages_act').filter(({ action }) => action.type !== 'read')).toEqual([]);
    await user.click(screen.getByRole('button', { name: 'Move to spam' }));
    await waitFor(() => expect(core.world.messages[1]?.mailboxIds).toEqual(['junk']));
  });

  it('disappears when it is turned off', async () => {
    fakeCore({ settings: { ...DEFAULT_SETTINGS, smartInbox: false } });
    await start();
    expect(screen.queryByRole('group', { name: 'Kinds of mail' })).not.toBeInTheDocument();
  });
});

describe('quick actions', () => {
  it('are offered on a right click, for every picked message', async () => {
    const core = fakeCore();
    const user = await start();
    fireEvent.click(screen.getByRole('option', { name: /Subject m1/ }), { ctrlKey: true });
    fireEvent.click(screen.getByRole('option', { name: /Subject m2/ }), { ctrlKey: true });
    fireEvent.contextMenu(screen.getByRole('option', { name: /Subject m2/ }), { button: 2 });
    const menu = within(screen.getByRole('menu', { name: 'Message actions' }));
    expect(menu.queryByRole('menuitem', { name: /^Reply/ })).not.toBeInTheDocument();
    await user.click(menu.getByRole('menuitem', { name: /^Archive/ }));
    await waitFor(() => expect(screen.getAllByRole('option')).toHaveLength(1));
    expect(core.calls('messages_act')[0]?.ids).toEqual(['m1', 'm2']);
  });

  it('snooze one message from its row', async () => {
    const core = fakeCore();
    const user = await start();
    const row = screen.getByRole('option', { name: /Subject m3/ });
    await user.click(within(row).getByTitle('Snooze'));
    await user.click(await screen.findByRole('menuitem', { name: /^Tomorrow morning/ }));
    await waitFor(() => expect(core.calls('messages_act')[0]).toMatchObject({ ids: ['m3'] }));
    // Using the buttons does not open the message.
    expect(screen.queryByRole('article')).not.toBeInTheDocument();
  });
});

it('opens sidebar search without filters and refocuses it on repeated clicks', async () => {
  fakeCore();
  const user = await start();
  const search = screen.getByRole('button', { name: 'Search all mail' });
  await user.click(search);
  const field = await screen.findByRole('searchbox', { name: 'Search All mail' });
  expect(field).toHaveFocus();
  expect(screen.queryByRole('form', { name: 'Search filters' })).toBeNull();
  await user.click(screen.getByRole('button', { name: 'Search filters' }));
  await user.click(screen.getByRole('button', { name: 'Done' }));
  expect(screen.queryByRole('form', { name: 'Search filters' })).toBeNull();
  await user.click(search);
  expect(field).toHaveFocus();
});

it('writes a search from the filters', async () => {
  const core = fakeCore();
  const user = await start();
  await user.keyboard('{Control>}f{/Control}');
  expect(await screen.findByRole('searchbox')).toHaveFocus();
  expect(screen.queryByRole('form', { name: 'Search filters' })).toBeNull();
  await user.click(screen.getByRole('button', { name: 'Search filters' }));
  const form = within(await screen.findByRole('form', { name: 'Search filters' }));
  await user.click(form.getByRole('button', { name: 'Unread' }));
  await user.type(form.getByLabelText('From'), 'sam roe');
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('form', { name: 'Search filters' })).toBeNull();
  expect(screen.getByRole('searchbox')).toHaveValue('from:"sam roe" is:unread');
  await waitFor(() =>
    expect(core.calls('messages_list').at(-1)?.request).toMatchObject({
      view: { kind: 'everything' },
      query: 'from:"sam roe" is:unread',
    }),
  );
});

it('hides everything but priority mail in Focus Mode until it ends', async () => {
  const core = fakeCore({ messages: [message('m1', { priority: true }), message('m2')] });
  const user = await start();
  await user.click(screen.getByRole('button', { name: 'Focus Mode' }));
  await user.click(screen.getByRole('menuitem', { name: '50 minutes' }));
  expect(await screen.findByRole('listbox', { name: 'Priority' })).toBeVisible();
  await waitFor(() => expect(screen.getAllByRole('option')).toHaveLength(1));
  expect(core.world.settings.focusUntil).toBeGreaterThan(Date.now() + 0.8 * HOUR);
  expect(screen.queryByRole('button', { name: 'Newsletters' })).not.toBeInTheDocument();
  await user.click(screen.getByRole('button', { name: 'End Focus Mode' }));
  expect(await screen.findByRole('button', { name: 'Newsletters' })).toBeVisible();
});

describe('newsletters', () => {
  const newsletter: Newsletter = {
    sender: { name: 'Weekly', email: 'news@example.org' },
    category: 'newsletters',
    total: 12,
    unread: 4,
    recent: 4,
    repeated: 0,
    inInbox: 9,
    firstAt: Date.now() - 900 * HOUR,
    lastAt: Date.now() - HOUR,
    lastMessageId: 'm1',
    lastSubject: 'Issue 12',
    unsubscribes: true,
  };

  it('are cleaned up with undo, and only trashed after a question', async () => {
    const core = fakeCore({
      handlers: {
        newsletters_list: () => [newsletter],
        newsletter_clean_up: () => ({ changed: 8, undo: [{ mailboxId: 'inbox', ids: ['m1'] }] }),
      },
    });
    const user = await start();
    await go(user, 'Newsletters');
    await user.click(await screen.findByRole('button', { name: 'Clean up Weekly' }));
    await user.click(screen.getByRole('menuitem', { name: 'Move everything to the trash…' }));
    expect(core.calls('newsletter_clean_up')).toEqual([]);
    await user.click(screen.getByRole('button', { name: 'Cancel' }));
    await user.click(screen.getByRole('button', { name: 'Clean up Weekly' }));
    await user.click(screen.getByRole('menuitem', { name: 'Archive all but the latest' }));
    await user.click(await screen.findByRole('button', { name: 'Undo' }));
    expect(core.calls('newsletter_clean_up')).toEqual([
      { sender: 'news@example.org', how: 'keepLatest' },
    ]);
    await waitFor(() =>
      expect(core.calls('messages_act').at(-1)?.action).toEqual({
        type: 'move',
        mailboxId: 'inbox',
      }),
    );
  });

  it('open a way to unsubscribe only when it is chosen, and promise nothing', async () => {
    const core = fakeCore({
      handlers: {
        newsletters_list: () => [newsletter],
        newsletter_links: () => ['https://lists.example.org/leave?id=1'],
      },
    });
    const user = await start();
    await go(user, 'Newsletters');
    await user.click(
      await screen.findByRole('button', { name: 'Ways to unsubscribe from Weekly' }),
    );
    expect(await screen.findByText('Website lists.example.org')).toBeVisible();
    expect(screen.getByText(/cannot tell whether the sender really stops/)).toBeVisible();
    expect(core.calls('link_open')).toEqual([]);
    await user.click(screen.getByRole('button', { name: 'Open in browser' }));
    expect(core.calls('link_open')).toEqual([{ url: 'https://lists.example.org/leave?id=1' }]);
  });
});

it('finds attachments, and tells stored files from missing ones', async () => {
  const file = (id: string | null, name: string): AttachmentEntry => ({
    id,
    name,
    kind: 'pdf',
    size: 5000,
    messageId: 'm1',
    threadId: 't-m1',
    accountId: 'a1',
    from: { name: 'Sam Roe', email: 'sam@example.org' },
    subject: 'Subject m1',
    receivedAt: Date.now(),
  });
  const core = fakeCore({
    handlers: {
      attachments_list: () => [file('x1', 'plan.pdf'), file(null, 'later.pdf')],
      attachment_save: () => true,
    },
  });
  const user = await start();
  await go(user, 'Attachments');
  await user.click(await screen.findByRole('button', { name: 'Save plan.pdf' }));
  expect(core.calls('attachment_save')).toEqual([{ id: 'x1' }]);
  expect(screen.queryByRole('button', { name: 'Save later.pdf' })).not.toBeInTheDocument();
  await user.selectOptions(screen.getByLabelText('Kind'), 'PDF');
  await waitFor(() =>
    expect(core.calls('attachments_list').at(-1)?.request).toMatchObject({ kind: 'pdf' }),
  );
  await user.click(screen.getByRole('button', { name: 'Open the message with later.pdf' }));
  expect(await openedSubject()).toBe('Subject m1');
});

describe('rules', () => {
  const rule = (id: string): Rule => ({
    id,
    name: `Rule ${id}`,
    enabled: true,
    accountId: null,
    matchAll: true,
    conditions: [{ field: 'from', test: 'contains', value: id }],
    actions: [{ type: 'star' }],
    stop: false,
  });

  it('are written, tested without effect, and stored', async () => {
    const core = fakeCore();
    const user = await start();
    await user.click(screen.getByRole('button', { name: 'Rules' }));
    expect(await screen.findByText(/run in VELORA on this computer/)).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'New rule' }));
    const dialog = within(screen.getByRole('dialog', { name: 'New rule' }));
    expect(dialog.getByRole('button', { name: 'Test' })).toBeDisabled();
    await user.type(dialog.getByLabelText('Name'), 'Large files');
    await user.selectOptions(dialog.getByLabelText('Part of the message'), 'Size in MB');
    await user.selectOptions(dialog.getByLabelText('Action'), 'Remind me to answer');
    await user.click(dialog.getByRole('button', { name: 'Test' }));
    expect(await dialog.findByText(/1 of the latest 3 messages would match/)).toBeVisible();
    expect(core.world.rules).toEqual([]);
    await user.click(dialog.getByRole('button', { name: 'Save rule' }));
    await waitFor(() =>
      expect(core.world.rules).toMatchObject([
        {
          name: 'Large files',
          conditions: [{ field: 'size', test: 'over', value: '10' }],
          actions: [{ type: 'followUp', days: 3 }],
        },
      ]),
    );
    expect(
      await screen.findByText(/If size in mb is over “10”: remind me in 3 days/),
    ).toBeVisible();
  });

  it('change their order', async () => {
    const core = fakeCore({ rules: [rule('a'), rule('b')] });
    const user = await start();
    await user.click(screen.getByRole('button', { name: 'Rules' }));
    await user.click(await screen.findByRole('button', { name: 'Run Rule b earlier' }));
    await waitFor(() => expect(core.world.rules.map(({ id }) => id)).toEqual(['b', 'a']));
  });
});

describe('shortcuts', () => {
  it('can be changed, but never mean two things', async () => {
    const core = fakeCore();
    const user = await start();
    await user.keyboard('{Control>},{/Control}');
    const sections = within(await screen.findByRole('navigation', { name: 'Settings' }));
    await user.click(sections.getByRole('button', { name: 'Shortcuts' }));
    const archive = within(await screen.findByRole('listitem', { name: 'Archive' }));
    await user.click(archive.getByRole('button', { name: 'Change' }));
    await user.keyboard('r');
    expect(archive.getByRole('alert')).toHaveTextContent('already means “Reply”');
    await user.keyboard('y');
    await waitFor(() => expect(core.world.settings.shortcuts).toEqual({ archive: 'y' }));
    await user.keyboard('2');
    await user.click(await screen.findByRole('option', { name: /Subject m1/ }));
    await screen.findByRole('article');
    await user.keyboard('e');
    expect(core.world.messages[0]?.mailboxIds).toEqual(['inbox']);
    await user.keyboard('y');
    await waitFor(() => expect(core.world.messages[0]?.mailboxIds).toEqual(['archive']));
  });
});

describe('assistant', () => {
  const external: AssistantStatus = {
    enabled: true,
    local: false,
    origin: 'https://ai.example.org',
    hasKey: true,
    needsConsent: true,
    needsChatConsent: true,
    problem: null,
  };

  it('does not exist until it is turned on', async () => {
    const core = fakeCore();
    const user = await start();
    await user.keyboard('j');
    await screen.findByRole('article');
    expect(screen.queryByRole('button', { name: 'Assistant' })).not.toBeInTheDocument();
    expect(core.calls('assistant_ask')).toEqual([]);
  });

  it('sends nothing to an external service before the person agrees', async () => {
    const core = fakeCore({
      settings: { ...DEFAULT_SETTINGS, assistant: 'external' },
      handlers: {
        assistant_status: () => ({
          ...external,
          needsConsent: core.world.settings.assistantConsent !== external.origin,
        }),
        assistant_ask: () => ({
          text: 'Sam asks about Friday.',
          subject: null,
          local: false,
          origin: external.origin,
          model: 'small',
        }),
      },
    });
    const user = await start();
    await user.keyboard('j');
    await user.click(await screen.findByRole('button', { name: 'Assistant' }));
    await user.click(screen.getByRole('menuitem', { name: 'Summarise the conversation' }));
    const question = within(await screen.findByRole('dialog'));
    expect(question.getByText(external.origin)).toBeVisible();
    await user.click(question.getByRole('button', { name: 'Do not send' }));
    expect(core.calls('assistant_ask')).toEqual([]);

    await user.click(screen.getByRole('button', { name: 'Assistant' }));
    await user.click(screen.getByRole('menuitem', { name: 'Summarise the conversation' }));
    await user.click(await screen.findByRole('button', { name: 'Agree and send' }));
    expect(await screen.findByText('Sam asks about Friday.')).toBeVisible();
    expect(screen.getByText(/Written by small/)).toBeVisible();
    expect(core.world.settings.assistantConsent).toBe(external.origin);
    expect(core.calls('draft_create')).toEqual([]);
  });
});

describe('connection status', () => {
  it('is not “Up to date” while a change waits for the server', async () => {
    const account = { ...WORK.account, lastSyncAt: Date.now() };
    const core = fakeCore({ accounts: [{ ...WORK, account, pending: 2 }] });
    const user = await start();
    await user.click(screen.getByRole('button', { name: 'Account diagnostics' }));
    expect(await screen.findByText('Synchronising')).toBeVisible();
    expect(screen.queryByText('Up to date')).not.toBeInTheDocument();
    core.world.accounts = [{ ...WORK, account }];
    await emit('core:event', { version: 2, event: { type: 'accountsChanged' } });
    expect(await screen.findByText('Up to date')).toBeVisible();
  });
});

it('keeps several drafts open at once', async () => {
  const core = fakeCore();
  const user = await start();
  await user.keyboard('c');
  const dialog = within(await screen.findByRole('dialog', { name: 'New message' }));
  await user.type(await dialog.findByLabelText('Subject'), 'First');
  await waitFor(() => expect(core.world.drafts[0]?.content.subject).toBe('First'));
  await user.click(dialog.getByRole('button', { name: /put aside/ }));
  await user.keyboard('c');
  const open = within(await screen.findByLabelText('Open drafts'));
  await user.click(open.getByRole('button', { name: /^Continue/ }));
  expect(await screen.findByDisplayValue('First')).toBeVisible();
});

it('reads only what changed', async () => {
  const core = fakeCore();
  await start();
  const lists = vi.fn(() => core.calls('messages_list').length);
  const before = lists();
  await emit('core:event', { version: 2, event: { type: 'outboxChanged' } });
  await waitFor(() => expect(core.calls('drafts_list').length).toBeGreaterThan(1));
  expect(lists()).toBe(before);
});

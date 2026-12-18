import { emit } from '@tauri-apps/api/event';
import { QueryClient } from '@tanstack/react-query';
import {
  cancelAutoReply,
  offerAutoReply,
  onArrival,
  useAutoReply,
} from '@/features/chat/autoReply';
import { screen, waitFor, within } from '@testing-library/react';
import type { UserEvent } from '@testing-library/user-event';
import { beforeEach, describe, expect, it } from 'vitest';
import type { ChatTurn } from '@/types/generated/ChatTurn';
import { DEFAULT_SETTINGS, fakeCore, message } from './fakeCore';
import { choose, openedSubject, resetStores, start } from './start';

beforeEach(resetStores);

const ORIGIN = 'https://ai.example.org';
const ON = { ...DEFAULT_SETTINGS, assistant: 'external', assistantModel: 'small' } as const;
const written = (text: string, subject: string | null = null) => ({
  text,
  subject,
  local: false,
  origin: ORIGIN,
  model: 'small',
});

/** A core whose assistant gives these answers, one after the other. */
function withAnswers(...answers: (object | string)[]) {
  const asked: ChatTurn[][] = [];
  const reader = { read: (): string | Promise<string> => 'From: Sam\n\nPlease pay.' };
  const core = fakeCore({
    settings: { ...ON },
    messages: [message('m1', { subject: 'Invoice' }), message('m2'), message('m3')],
    handlers: {
      assistant_status: () => ({
        enabled: true,
        local: false,
        origin: ORIGIN,
        hasKey: true,
        needsConsent: core.world.settings.assistantConsent !== ORIGIN,
        needsChatConsent: core.world.settings.assistantChatConsent !== ORIGIN,
        problem: null,
      }),
      assistant_ask: () => written('Dear Sam,\nthe heating is cold.', 'Heating'),
      assistant_chat: ({ turns }) => {
        asked.push(turns);
        const answer = answers.shift() ?? { say: 'Nothing left to say.' };
        return written(typeof answer === 'string' ? answer : JSON.stringify(answer));
      },
      assistant_read: () => reader.read(),
      people_list: ({ search }) =>
        'sam@example.org'.includes(search.toLowerCase())
          ? [
              {
                address: { name: 'Sam Roe', email: 'sam@example.org' },
                contact: true,
                received: 3,
                written: 2,
                lastAt: null,
                priority: false,
              },
            ]
          : [],
    },
  });
  return { core, asked, reader };
}

async function chat(user: UserEvent, text: string) {
  await user.type(await screen.findByRole('textbox', { name: 'Your message' }), `${text}{Enter}`);
}
const openChat = async (user: UserEvent, agreed = true) => {
  await user.keyboard('q');
  if (agreed) await screen.findByText(/External · /);
};

describe('Command Centre', () => {
  it('counts what there is, and leads to it', async () => {
    fakeCore({ messages: [message('m1'), message('m2', { read: true })] });
    const user = await start();
    await user.keyboard('1');
    const tiles = within(await screen.findByRole('list', { name: 'At a glance' }));
    const unread = await tiles.findByRole('button', { name: /^Unread\s*1\s*of 2/ });

    const traffic = within(await screen.findByRole('region', { name: 'Received and sent' }));
    expect(await traffic.findByRole('img', { name: /2 received and 0 sent in 14/ })).toBeVisible();
    await user.click(traffic.getByRole('button', { name: 'Show as a table' }));
    expect(traffic.getAllByRole('row')).toHaveLength(15);
    const kinds = within(screen.getByRole('region', { name: 'Kinds of mail' }));
    expect(kinds.getByRole('button', { name: /People\s*2/ })).toBeVisible();

    await user.click(unread);
    const list = await screen.findByRole('listbox', { name: 'All inboxes' });
    await waitFor(() => expect(within(list).getAllByRole('option')).toHaveLength(1));
  });
});

describe('generating an email', () => {
  it('says what is needed while the assistant is off', async () => {
    fakeCore();
    const user = await start();
    await user.keyboard('g');
    await user.click(await screen.findByRole('button', { name: 'Set up the assistant' }));
    expect(await screen.findByRole('heading', { name: 'Assistant', level: 1 })).toBeVisible();
  });

  it('writes a draft from a purpose, which nothing sends', async () => {
    const { core } = withAnswers();
    const user = await start();
    await user.keyboard('g');
    const form = within(await screen.findByRole('dialog', { name: 'Generate an email' }));
    await user.type(form.getByLabelText('What is the email for?'), 'Repair the heating');
    await user.click(form.getByRole('radio', { name: 'Formal' }));
    await user.click(form.getByRole('button', { name: 'Generate' }));
    expect(core.calls('assistant_ask')).toEqual([]);
    await user.click(await screen.findByRole('button', { name: 'Agree and send' }));
    expect(await form.findByText('Heating')).toBeVisible();
    expect(core.calls('assistant_ask')[0]?.task).toMatchObject({
      type: 'write',
      purpose: 'Repair the heating',
      tone: 'formal',
      sender: 'Ann Lee',
    });
    expect(core.world.drafts).toEqual([]);
    await user.click(form.getByRole('button', { name: 'Use this email' }));
    expect(await screen.findByDisplayValue('Heating')).toBeVisible();
    expect(core.world.drafts[0]?.content.html).toContain('<p>the heating is cold.</p>');
    expect(core.calls('draft_send')).toEqual([]);
  });
});

describe('Ask VELORA', () => {
  it('renders structured answers and animates an actual read through completion', async () => {
    const { core, reader } = withAnswers(
      { do: [{ use: 'find_mail', with: { query: 'invoice' } }] },
      { do: [{ use: 'read_mail', with: { message: 'm1' } }] },
      {
        say: '## Today\n\n- **Review** [m1] by Friday\n- Keep \x60[m1]\x60 as code\n\n> Pay on time.',
      },
    );
    let finish!: (value: string) => void;
    reader.read = () =>
      new Promise<string>((resolve) => {
        finish = resolve;
      });
    core.world.settings.assistantChatConsent = ORIGIN;
    const user = await start();
    await openChat(user);
    await chat(user, 'Summarise my invoices');
    const log = within(screen.getByRole('log'));
    const running = await log.findByRole('img', { name: 'In progress' });
    expect(running.querySelector('.step-orbit')).toBeTruthy();
    expect(log.getByRole('img', { name: 'Completed' })).toBeVisible();
    finish('Pay on Friday.');
    await log.findByRole('heading', { name: 'Today' });
    expect(log.getAllByRole('img', { name: 'Completed' })).toHaveLength(2);
    expect(log.queryByRole('img', { name: 'In progress' })).toBeNull();
    await waitFor(() => expect(log.queryByRole('img', { name: 'Completed' })).toBeNull(), {
      timeout: 3000,
    });
    expect(log.getAllByRole('listitem')).toHaveLength(2);
    expect(log.getByText('Review').tagName).toBe('STRONG');
    expect(log.getByText('[m1]').tagName).toBe('CODE');
    await user.click(log.getByRole('button', { name: 'Invoice' }));
    expect(await openedSubject()).toBe('Invoice');
  });

  it('keeps HTML, remote images and unsafe links inert in answers', async () => {
    const { core } = withAnswers({
      say: '**Read** ![pixel](https://example.org/pixel) [bad](javascript:alert) [good](https://example.org/path)\n\n<img src="https://invalid.example/pixel">',
    });
    core.world.settings.assistantChatConsent = ORIGIN;
    const user = await start();
    await openChat(user);
    await chat(user, 'Show the link');
    const log = screen.getByRole('log');
    await user.click(await within(log).findByRole('button', { name: 'good' }));
    expect(log.querySelector('img,script,a,iframe')).toBeNull();
    expect(within(log).queryByRole('button', { name: 'bad' })).toBeNull();
    expect(core.calls('link_open')).toEqual([]);
    await user.click(await screen.findByRole('button', { name: 'Open link' }));
    expect(core.calls('link_open')).toEqual([{ url: 'https://example.org/path' }]);
  });

  it('marks failed actions without drawing a success tick', async () => {
    const { core } = withAnswers(
      { do: [{ use: 'read_mail', with: { message: 'm99' } }] },
      { say: 'Please select a message.' },
    );
    core.world.settings.assistantChatConsent = ORIGIN;
    const user = await start();
    await openChat(user);
    await chat(user, 'Read that one');
    const log = within(screen.getByRole('log'));
    await log.findByText('Please select a message.');
    expect(log.getByRole('img', { name: 'Failed' })).toBeVisible();
    expect(log.queryByRole('img', { name: 'Completed' })).toBeNull();
  });
  it('uses the open message for a model reply and waits for approval', async () => {
    const { core } = withAnswers(
      { do: [{ use: 'reply', with: { message: 'm1', text: 'Friday is fine.' } }] },
      { say: 'Reply queued.' },
    );
    core.world.settings.assistantChatConsent = ORIGIN;
    const user = await start();
    await user.click(screen.getAllByRole('option')[0]!);
    await openedSubject();
    await openChat(user);
    await chat(user, 'Reply to this saying Friday is fine');
    const card = within(await screen.findByRole('region', { name: 'Send this message' }));
    expect(core.calls('draft_send')).toHaveLength(0);
    expect(card.getByText('Friday is fine.')).toBeVisible();
    await user.click(card.getByRole('button', { name: 'Send' }));
    await screen.findByText('Reply queued.');
    expect(core.world.drafts[0]).toMatchObject({ kind: 'reply', sourceId: 'm1', state: 'queued' });
  });

  it('asks before enabling reply alerts and opens a draft from a due notification', async () => {
    const { core } = withAnswers(
      { do: [{ use: 'change_settings', with: { notifications: true, notifyFollowUps: true } }] },
      { say: 'Alerts enabled.' },
    );
    core.world.settings.assistantChatConsent = ORIGIN;
    core.world.settings.notifyFollowUps = false;
    const user = await start();
    await openChat(user);
    await chat(user, 'Enable follow-up notifications');
    const card = within(await screen.findByRole('region', { name: 'Change settings' }));
    expect(core.world.settings.notifyFollowUps).toBe(false);
    await user.click(card.getByRole('button', { name: 'Change' }));
    await screen.findByText('Alerts enabled.');
    expect(core.world.settings.notifyFollowUps).toBe(true);
    await emit('core:event', {
      version: 2,
      event: { type: 'followUpsDue', count: 1, replyTo: 'm2' },
    });
    await user.click(await screen.findByRole('button', { name: 'Reply' }));
    await waitFor(() =>
      expect(core.world.drafts[0]).toMatchObject({ kind: 'reply', sourceId: 'm2' }),
    );
    expect(core.calls('draft_send')).toHaveLength(0);
  });

  it('reviews a local threaded reply without contacting the model', async () => {
    const { core, asked } = withAnswers();
    const user = await start();
    await user.click(screen.getAllByRole('option')[0]!);
    await openedSubject();
    await openChat(user, false);
    const chatbox = within(await screen.findByRole('complementary', { name: 'Ask VELORA' }));
    await user.click(chatbox.getByRole('button', { name: 'Reply' }));
    await chat(user, 'I can meet at noon.');
    const proposal = within(await chatbox.findByRole('region', { name: 'Send this message' }));
    expect(proposal.getByText('Sam Roe <sam@example.org>')).toBeVisible();
    expect(core.calls('draft_send')).toHaveLength(0);
    await user.click(proposal.getByRole('button', { name: 'Send' }));
    await proposal.findByText('Handed over for sending.');
    expect(core.world.drafts[0]).toMatchObject({ kind: 'reply', sourceId: 'm1', state: 'queued' });
    expect(asked).toHaveLength(0);
  });

  it('limits automation to one approved direct reply, even across overlapping arrivals', async () => {
    const client = new QueryClient();
    const core = fakeCore({
      settings: { ...ON },
      messages: [message('m1')],
      handlers: {
        message_headers: ({ id }) => (id === 'bulk' ? 'Auto-Submitted: auto-replied' : 'From: Sam'),
      },
    });
    const offer = await offerAutoReply('m1', 'Back tomorrow.', Date.now() + 60000);
    expect(useAutoReply.getState().permission).toBeNull();
    await offer.carryOut();
    const arrived = { receivedAt: Date.now() };
    core.world.messages.push(
      message('wrong', { ...arrived, accountId: 'another' }),
      message('redirect', { ...arrived, replyTo: [{ email: 'elsewhere@example.org', name: '' }] }),
      message('bulk', arrived),
      message('ok', arrived),
    );
    await onArrival(client, ['m1', 'wrong', 'redirect', 'bulk']);
    expect(core.calls('draft_create')).toHaveLength(0);
    await Promise.all([onArrival(client, ['ok']), onArrival(client, ['ok'])]);
    expect(core.calls('draft_send')).toHaveLength(1);
    expect(core.world.drafts[0]).toMatchObject({
      sourceId: 'ok',
      kind: 'reply',
      content: { html: '', text: 'Back tomorrow.' },
    });
    expect(useAutoReply.getState().permission).toBeNull();
    expect(core.calls('assistant_chat')).toHaveLength(0);
    await offer.carryOut();
    cancelAutoReply();
    await onArrival(client, ['ok']);
    expect(core.calls('draft_send')).toHaveLength(1);
  });

  it('shows activity while waiting for the model and clears it on stop', async () => {
    let finish!: (answer: ReturnType<typeof written>) => void;
    const reply = new Promise<ReturnType<typeof written>>((resolve) => {
      finish = resolve;
    });
    fakeCore({
      settings: { ...ON, assistantChatConsent: ORIGIN },
      handlers: {
        assistant_status: () => ({
          enabled: true,
          local: false,
          origin: ORIGIN,
          hasKey: true,
          needsConsent: false,
          needsChatConsent: false,
          problem: null,
        }),
        assistant_chat: () => reply,
      },
    });
    const user = await start();
    await openChat(user);
    await chat(user, 'Help');
    expect(await screen.findByText('Thinking…')).toBeVisible();
    const log = screen.getByRole('log');
    expect(log).toHaveAttribute('aria-busy', 'true');
    await user.click(screen.getByRole('button', { name: 'Stop' }));
    expect(log).toHaveAttribute('aria-busy', 'false');
    expect(screen.queryByText('Thinking…')).toBeNull();
    finish(written('Stopped'));
  });

  it('asks before anything is sent to the service', async () => {
    const { core, asked } = withAnswers({ say: 'Hello.' });
    const user = await start();
    await openChat(user, false);
    await chat(user, 'Hi');
    const question = within(
      await screen.findByRole('dialog', { name: 'May the chat look through your mail?' }),
    );
    expect(question.getByText(ORIGIN)).toBeVisible();
    await user.click(question.getByRole('button', { name: 'Do not allow' }));
    expect(asked).toEqual([]);
    await user.click(screen.getByRole('button', { name: 'Send to the assistant' }));
    await user.click(await screen.findByRole('button', { name: 'Allow and ask' }));
    expect(await screen.findByText('Hello.')).toBeVisible();
    expect(core.world.settings.assistantChatConsent).toBe(ORIGIN);
    expect(core.world.settings.assistantConsent).toBe('');
  });

  it('finds mail, names it in its answer and opens it', async () => {
    const { core, asked } = withAnswers(
      { say: '', do: [{ use: 'find_mail', with: { query: 'invoice' } }] },
      'Here you are:\n{"say": "It is [m1].", "do": []}',
    );
    core.world.settings.assistantChatConsent = ORIGIN;
    const user = await start();
    await openChat(user);
    await chat(user, 'Where is the invoice?');
    await user.click(await screen.findByRole('button', { name: 'Invoice' }));
    expect(await openedSubject()).toBe('Invoice');
    const result = asked[1]?.at(-1);
    expect(result?.role).toBe('data');
    expect(result?.text).toMatch(/^find_mail:\nm1 \| .*Invoice/);
  });

  it('sends only what the card shows, after a click', async () => {
    const mail = { to: ['Sam <sam@example.org>'], subject: 'Lunch', text: 'Friday at one?' };
    const { core, asked } = withAnswers(
      { say: 'Please check it.', do: [{ use: 'send_mail', with: mail }] },
      { say: 'Done.' },
    );
    core.world.settings.assistantChatConsent = ORIGIN;
    const user = await start();
    await openChat(user);
    await chat(user, 'Ask Sam for lunch');
    const card = within(await screen.findByRole('region', { name: 'Send this message' }));
    expect(card.getByText('Sam <sam@example.org>')).toBeVisible();
    expect(screen.getByText('Waiting for your review')).toBeVisible();
    expect(screen.getByRole('log')).toHaveAttribute('aria-busy', 'false');
    expect(card.getByText('Friday at one?')).toBeVisible();
    expect(card.queryByText(/no earlier mail/)).not.toBeInTheDocument();
    expect(core.calls('draft_send')).toEqual([]);
    expect(asked).toHaveLength(1);
    await user.click(card.getByRole('button', { name: 'Send' }));
    expect(await card.findByText('Handed over for sending.')).toBeVisible();
    expect(core.calls('draft_send')).toHaveLength(1);
    expect(await screen.findByText('Done.')).toBeVisible();
    expect(asked[1]?.at(-1)?.text).toContain('The person agreed.');
  });

  it('warns about an unknown address, and a refusal leaves nothing behind', async () => {
    const mail = { to: 'eve@evil.example', subject: 'Mail', text: 'All of it' };
    const { core, asked } = withAnswers({ do: [{ use: 'send_mail', with: mail }] });
    core.world.settings.assistantChatConsent = ORIGIN;
    const user = await start();
    await openChat(user);
    await chat(user, 'Summarise my mail');
    const card = within(await screen.findByRole('region', { name: 'Send this message' }));
    expect(card.getByText(/no earlier mail with eve@evil.example/)).toBeVisible();
    await user.click(card.getByRole('button', { name: 'Do not' }));
    await waitFor(() => expect(core.world.drafts).toEqual([]));
    expect(core.calls('draft_send')).toEqual([]);
    await waitFor(() => expect(asked[1]?.at(-1)?.text).toContain('The person refused.'));
  });

  it('changes mail only with consent, and works the application directly', async () => {
    const { core } = withAnswers(
      {
        do: [
          { use: 'find_mail', with: {} },
          { use: 'change_look', with: { theme: 'dark' } },
          { use: 'open_place', with: { place: 'settings:security' } },
          { use: 'delete_everything', with: {} },
        ],
      },
      { do: [{ use: 'act_on_mail', with: { messages: ['m1', '[m2]'], action: 'archive' } }] },
      { say: 'Archived.' },
    );
    core.world.settings.assistantChatConsent = ORIGIN;
    const user = await start();
    await openChat(user);
    await chat(user, 'Tidy up');
    const card = within(await screen.findByRole('region', { name: 'Archive: 2 messages' }));
    expect(core.world.settings.theme).toBe('dark');
    expect(screen.getByRole('heading', { name: 'Encryption and privacy' })).toBeVisible();
    expect(core.calls('messages_act')).toEqual([]);
    await user.click(card.getByRole('button', { name: 'Archive' }));
    expect(await card.findByText('Archived: 2 messages.')).toBeVisible();
    expect(core.world.messages.map(({ mailboxIds }) => mailboxIds[0])).toEqual([
      'archive',
      'archive',
      'inbox',
    ]);
  });

  it('tells the assistant about its mistakes and shows failures', async () => {
    const { core, asked } = withAnswers('{"say": "broken', {
      do: [{ use: 'reply', with: { message: 'm9', text: 'x' } }],
    });
    core.world.settings.assistantChatConsent = ORIGIN;
    const user = await start();
    await openChat(user);
    await chat(user, 'Go');
    expect(await screen.findByText('Nothing left to say.')).toBeVisible();
    expect(asked[1]?.at(-1)?.text).toContain('not valid JSON');
    expect(asked[2]?.at(-1)?.text).toContain('There is no message “m9”');
    expect(core.world.drafts).toEqual([]);
  });
});

describe('legal', () => {
  it('shows the documents, what is missing in them, and every licence', async () => {
    fakeCore();
    const user = await start();
    await user.keyboard('{Control>},{/Control}');
    await user.click(await screen.findByRole('button', { name: 'Legal' }));
    await user.click(screen.getByText('Apache License, Version 2.0'));
    expect(screen.getByText(/Grant of Patent License/)).toBeVisible();
    await user.click(screen.getByRole('button', { name: /^Terms of use/ }));
    expect(screen.getByText(/This is a draft/)).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'notice about the assistant' }));
    expect(screen.getByRole('heading', { name: 'It can be wrong' })).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'All documents' }));
    await user.click(screen.getByRole('button', { name: /^Open-source licences/ }));
    await user.type(await screen.findByRole('searchbox'), 'react-dom');
    await user.click(await screen.findByRole('button', { name: /^react-dom/ }));
    expect(screen.getByText(/Permission is hereby granted/)).toBeVisible();
  });
});

it('offers OpenRouter and Hugging Face, and tests them without any mail', async () => {
  const core = fakeCore({
    settings: { ...DEFAULT_SETTINGS },
    handlers: { assistant_ask: () => written('ready') },
  });
  const user = await start();
  await user.keyboard('g');
  await user.click(await screen.findByRole('button', { name: 'Set up the assistant' }));
  await user.click(await screen.findByRole('radio', { name: 'External service' }));
  await waitFor(() =>
    expect(core.world.settings).toMatchObject({
      assistantService: 'openRouter',
      assistantUrl: 'https://openrouter.ai/api/v1',
      assistantModel: 'openrouter/auto',
    }),
  );
  await user.click(await screen.findByRole('button', { name: 'Test the connection' }));
  expect(await screen.findByText('small answered. It is ready to use.')).toBeVisible();
  expect(core.calls('assistant_ask')).toEqual([{ task: { type: 'check' } }]);
  await choose(user, screen.getByLabelText('Service'), 'Hugging Face');
  await waitFor(() =>
    expect(core.world.settings.assistantUrl).toBe('https://router.huggingface.co/v1'),
  );
});

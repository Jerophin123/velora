import { emit } from '@tauri-apps/api/event';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { App } from '@/app/App';
import { DEFAULT_SETTINGS, failure, fakeCore, READY } from './fakeCore';
import { viewport } from './setup';
import { choose, resetStores, start } from './start';

beforeEach(resetStores);

describe('updates', () => {
  const offering = (handlers: Parameters<typeof fakeCore>[0]) =>
    fakeCore({
      ...handlers,
      handlers: {
        system_status: () => ({ ...READY, updates: 'here' }),
        update_check: () => '0.2.0',
        ...handlers?.handlers,
      },
    });

  it('offers a new version, and saves what is being written before it installs', async () => {
    const core = offering({ handlers: { update_install: () => null } });
    const user = await start();
    const notice = within(await screen.findByRole('region', { name: 'Update' }));
    expect(notice.getByText('VELORA 0.2.0')).toBeVisible();
    expect(core.calls('update_install')).toHaveLength(0);
    await user.keyboard('c');
    await user.type(await screen.findByLabelText('Subject'), 'Unfinished');
    await user.click(notice.getByRole('button', { name: 'Update and restart' }));
    await waitFor(() => expect(core.calls('update_install')).toHaveLength(1));
    expect(core.world.drafts[0]?.content.subject).toBe('Unfinished');
  });

  it('does not look by itself when that is switched off', async () => {
    const core = offering({});
    core.world.settings.lookForUpdates = false;
    const user = await start();
    await user.keyboard('{Control>},{/Control}');
    await user.click(await screen.findByRole('button', { name: 'About' }));
    expect(await screen.findByText('VELORA has not looked yet.')).toBeVisible();
    expect(core.calls('update_check')).toHaveLength(0);
    await user.click(screen.getByRole('button', { name: 'Look for updates' }));
    expect(await screen.findByText('Version 0.2.0 is available.')).toBeVisible();
  });

  it('leaves updates to the system where a package manager owns VELORA', async () => {
    const core = offering({
      handlers: { system_status: () => ({ ...READY, updates: 'system' }) },
    });
    const user = await start();
    await user.keyboard('{Control>},{/Control}');
    await user.click(await screen.findByRole('button', { name: 'About' }));
    expect(await screen.findByText(/come with the updates of your system/)).toBeVisible();
    expect(core.calls('update_check')).toHaveLength(0);
  });
});

describe('startup', () => {
  it('explains why the core could not start', async () => {
    const message = 'The local database is damaged.';
    fakeCore({
      handlers: { system_status: () => ({ ...READY, core: { state: 'failed', message } }) },
    });
    render(<App />);
    expect(await screen.findByRole('alert')).toHaveTextContent(message);
  });

  it('follows the system theme until a theme is chosen', async () => {
    viewport.dark = true;
    fakeCore();
    const user = await start();
    expect(document.documentElement.dataset['theme']).toBe('dark');
    await user.keyboard('{Control>},{/Control}');
    await user.click(await screen.findByRole('radio', { name: 'Light' }));
    expect(document.documentElement.dataset['theme']).toBe('light');
  });
});

describe('settings', () => {
  it('stores a change through the Rust bridge', async () => {
    const core = fakeCore();
    const user = await start();
    await user.keyboard('{Control>},{/Control}');
    await user.click(await screen.findByRole('button', { name: 'Notifications' }));
    await user.click(screen.getByRole('switch', { name: 'Show notifications' }));
    await waitFor(() =>
      expect(core.calls('settings_update')).toEqual([{ patch: { notifications: false } }]),
    );
    expect(screen.getByRole('switch', { name: 'Show notifications' })).not.toBeChecked();
    expect(screen.queryByRole('button', { name: 'Show an example' })).not.toBeInTheDocument();
    await user.click(screen.getByRole('switch', { name: 'Show notifications' }));
    await user.click(await screen.findByRole('button', { name: 'Show an example' }));
    await waitFor(() => expect(core.calls('notice_test')).toHaveLength(1));
  });

  it('reverts and reports a change that could not be stored', async () => {
    fakeCore({
      handlers: {
        settings_update: () => {
          // eslint-disable-next-line @typescript-eslint/only-throw-error -- the shape Rust sends
          throw failure('storage', 'Your settings could not be read or saved.');
        },
      },
    });
    const user = await start();
    await user.keyboard('{Control>},{/Control}');
    await user.click(await screen.findByRole('radio', { name: 'Dark' }));
    expect(await screen.findByText('Your settings could not be read or saved.')).toBeVisible();
    await waitFor(() => expect(screen.getByRole('radio', { name: 'System' })).toBeChecked());
  });

  it('applies a change announced by Rust and ignores unknown event versions', async () => {
    fakeCore();
    await start();
    const settings = { ...DEFAULT_SETTINGS, theme: 'dark' };
    await emit('settings:updated', { version: 99, settings });
    expect(document.documentElement.dataset['theme']).toBe('light');
    await emit('settings:updated', { version: 2, settings });
    await waitFor(() => expect(document.documentElement.dataset['theme']).toBe('dark'));
  });
});

describe('first start', () => {
  const suggestion = {
    config: {
      name: 'ann@example.org',
      email: 'ann@example.org',
      provider: 'custom',
      protocol: 'imap',
      auth: 'password',
      username: 'ann@example.org',
      incoming: { host: 'imap.example.org', port: 993, security: 'tls' },
      outgoing: { host: 'smtp.example.org', port: 465, security: 'tls' },
      outgoingSignIn: 'same',
      outgoingUsername: '',
      syncDays: 90,
      deleteAfterDays: null,
    },
    found: true,
    signIn: ['password'],
    appPasswordUrl: null,
  } as const;

  it('leads from an empty profile to the inbox', async () => {
    let attempts = 0;
    const core = fakeCore({
      accounts: [],
      settings: { ...DEFAULT_SETTINGS, setupStep: 'welcome' },
      handlers: {
        account_suggest: () => ({ ...suggestion, signIn: ['password'] }),
        account_check_new: () => {
          attempts += 1;
          // eslint-disable-next-line @typescript-eslint/only-throw-error -- the shape Rust sends
          if (attempts === 1) throw failure('auth', 'The server rejected the password.');
          return { capabilities: [], mailboxes: 5, incomingMs: 12, outgoingMs: 8 };
        },
        account_check: () => ({ capabilities: [], mailboxes: 5, incomingMs: 12, outgoingMs: 8 }),
        account_add: ({ config }) => {
          const account = { ...config, id: 'a1', lastSyncAt: null };
          const identity = {
            id: 'i1',
            accountId: 'a1',
            name: '',
            email: config.email,
            signature: '',
            isDefault: true,
          };
          const info = {
            account,
            status: { state: 'syncing', mailbox: 'INBOX' } as const,
            identities: [identity],
            pending: 0,
          };
          core.world.accounts = [info];
          return info;
        },
      },
    });
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole('button', { name: 'Connect your email' }));
    await user.click(await screen.findByRole('button', { name: /^Other/ }));
    await user.type(screen.getByLabelText('Email address'), 'ann@example.org');
    await user.click(screen.getByRole('button', { name: 'Continue' }));

    const password = await screen.findByLabelText('Password');
    expect(password).toHaveAttribute('type', 'password');
    await user.type(password, 'wrong');
    await user.click(screen.getByRole('button', { name: 'Connect' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('rejected the password');
    await user.click(screen.getByRole('button', { name: 'Connect' }));

    const checks = within(await screen.findByRole('list', { name: 'Connection' }));
    expect(checks.getByText('Incoming mail works')).toBeVisible();
    // The account is being read, and the setup hears about the end of it.
    expect(screen.getByText('Synchronising')).toBeVisible();
    const status = { state: 'offline', message: 'No network.', retryAt: Date.now() + 60_000 };
    const event = { type: 'accountStatus', accountId: 'a1', status };
    await emit('core:event', { version: 2, event });
    expect(await screen.findByText('Offline')).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Continue' }));

    await user.type(await screen.findByLabelText('Your name'), 'Ann Lee');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('radio', { name: 'Dark' }));
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('radio', { name: 'Command Centre' }));
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('button', { name: 'Enter VELORA' }));
    expect(await screen.findByRole('region', { name: 'Recent messages' })).toBeVisible();

    expect(core.world.settings).toMatchObject({ setupStep: 'done', theme: 'dark' });
    expect(core.world.accounts[0]?.identities[0]?.name).toBe('Ann Lee');
  });

  it('sets up an old server with its own outgoing sign-in, and warns about it', async () => {
    const checked = vi.fn();
    fakeCore({
      accounts: [],
      settings: { ...DEFAULT_SETTINGS, setupStep: 'account' },
      handlers: {
        account_suggest: () => ({ ...suggestion, found: false, signIn: ['password'] }),
        account_check_new: (payload) => {
          checked(payload);
          // eslint-disable-next-line @typescript-eslint/only-throw-error -- the shape Rust sends
          throw failure('auth', 'The server rejected the password.');
        },
      },
    });
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole('button', { name: /^Other/ }));
    await user.type(screen.getByLabelText('Email address'), 'ann@example.org');
    await user.click(screen.getByRole('button', { name: 'Continue' }));

    const incoming = within(await screen.findByRole('group', { name: 'Incoming mail (IMAP)' }));
    const outgoing = within(screen.getByRole('group', { name: 'Outgoing mail (SMTP)' }));
    await choose(user, outgoing.getByLabelText('Security'), 'STARTTLS');
    expect(outgoing.getByLabelText('Port')).toHaveValue('587');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    await choose(user, incoming.getByLabelText('Security'), 'None');
    expect(incoming.getByLabelText('Port')).toHaveValue('143');
    expect(screen.getByRole('alert')).toHaveTextContent('Without encryption');
    await choose(
      user,
      outgoing.getByLabelText('Sign-in for outgoing mail'),
      'Own user name and password',
    );
    await user.clear(outgoing.getByLabelText('Outgoing user name'));
    await user.type(outgoing.getByLabelText('Outgoing user name'), 'relay');
    await user.type(outgoing.getByLabelText('Outgoing password'), 'other');
    await user.type(screen.getByLabelText('Password'), 'secret');
    await user.click(screen.getByRole('button', { name: 'Connect without encryption' }));
    await waitFor(() => expect(checked).toHaveBeenCalled());
    expect(checked.mock.calls[0]?.[0]).toMatchObject({
      outgoingPassword: 'other',
      proof: { type: 'password', password: 'secret' },
      config: {
        incoming: { port: 143, security: 'none' },
        outgoing: { port: 587, security: 'startTls' },
        outgoingSignIn: 'own',
        outgoingUsername: 'relay',
      },
    });
  });

  it('continues where it was left and can be skipped', async () => {
    const core = fakeCore({
      accounts: [],
      messages: [],
      settings: { ...DEFAULT_SETTINGS, setupStep: 'account' },
    });
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole('button', { name: 'Do this later' }));
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    expect(await screen.findByRole('heading', { name: 'How do you like to work?' })).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Back' }));
    expect(await screen.findByRole('radio', { name: 'Dark' })).toBeVisible();
    expect(core.world.settings.setupStep).toBe('appearance');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    await user.click(await screen.findByRole('button', { name: 'Continue' }));
    expect(await screen.findByText(/No account is connected yet/)).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Enter VELORA' }));
    expect(await screen.findByText('No account connected')).toBeVisible();
    expect(core.world.settings.setupStep).toBe('done');
  });

  it('says so when a provider cannot be used with this build', async () => {
    fakeCore({
      accounts: [],
      settings: { ...DEFAULT_SETTINGS, setupStep: 'account' },
      handlers: {
        account_suggest: () => ({
          ...suggestion,
          config: { ...suggestion.config, provider: 'microsoft', auth: 'oauth' },
          signIn: [],
        }),
      },
    });
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole('button', { name: /^Microsoft/ }));
    await user.type(screen.getByLabelText('Email address'), 'ann@example.org');
    await user.click(screen.getByRole('button', { name: 'Continue' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('has not been registered');
    expect(screen.queryByRole('button', { name: 'Connect' })).not.toBeInTheDocument();
  });
});

describe('command palette', () => {
  it('finds and runs a command', async () => {
    fakeCore();
    const user = await start();
    await user.keyboard('{Control>}k{/Control}');
    await user.type(screen.getByRole('combobox'), 'rules');
    await user.keyboard('{Enter}');
    expect(await screen.findByRole('heading', { name: 'Rules', level: 1 })).toBeVisible();
    expect(screen.queryByRole('combobox')).not.toBeInTheDocument();
  });
});

describe('what is new and the tour', () => {
  /** Pages through the news to its last page. */
  const toTheEnd = async (user: ReturnType<typeof userEvent.setup>) => {
    const start = screen.queryByRole('button', { name: 'See what is new' });
    if (start) await user.click(start);
    while (screen.queryByRole('button', { name: 'Next' })) {
      await user.click(screen.getByRole('button', { name: 'Next' }));
    }
  };

  it('shows the news of a new version once, then VELORA', async () => {
    const core = fakeCore({
      handlers: { system_status: () => ({ ...READY, appVersion: '1.0.0' }) },
    });
    const user = userEvent.setup();
    render(<App />);
    const news = await screen.findByRole('main', { name: 'What is new' });
    expect(within(news).getByRole('heading', { name: 'VELORA 1.0' })).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'See what is new' }));
    expect(screen.getByRole('heading', { name: 'Light or dark, per message' })).toBeVisible();
    await toTheEnd(user);
    expect(screen.getByRole('heading', { name: 'And a few smaller things' })).toBeVisible();
    await user.click(screen.getByRole('button', { name: 'Continue to VELORA' }));
    await screen.findByRole('navigation', { name: 'Main' });
    expect(core.world.settings.seenVersion).toBe('1.0.0');
    expect(core.world.settings.tourPending).toBe(false);
  });

  it('starts the tour from the news, and ends it for good', async () => {
    const core = fakeCore({
      handlers: { system_status: () => ({ ...READY, appVersion: '1.0.0' }) },
    });
    const user = userEvent.setup();
    render(<App />);
    await screen.findByRole('main', { name: 'What is new' });
    await toTheEnd(user);
    await user.click(screen.getByRole('button', { name: 'Show me around' }));
    const tour = await screen.findByRole('dialog', { name: 'Welcome to VELORA' });
    await user.click(within(tour).getByRole('button', { name: 'Start' }));
    while (!screen.queryByRole('button', { name: 'Done' })) {
      await user.click(screen.getByRole('button', { name: 'Next' }));
    }
    await user.click(screen.getByRole('button', { name: 'Done' }));
    await waitFor(() => expect(screen.queryByRole('dialog')).toBeNull());
    expect(core.world.settings.tourPending).toBe(false);
  });

  it('gives someone new the tour instead of the news', async () => {
    const core = fakeCore({ settings: { ...DEFAULT_SETTINGS, setupStep: 'welcome' } });
    const user = userEvent.setup();
    render(<App />);
    await user.click(await screen.findByRole('button', { name: 'Look around first' }));
    expect(await screen.findByRole('dialog', { name: 'Welcome to VELORA' })).toBeVisible();
    expect(core.world.settings.seenVersion).toBe(READY.appVersion);
    await user.keyboard('{Escape}');
    await waitFor(() => expect(core.world.settings.tourPending).toBe(false));
  });
});

describe('checking for mail', () => {
  it('turns its arrows until the accounts have answered', async () => {
    let answer = () => {};
    fakeCore({
      handlers: {
        sync_now: () =>
          new Promise<null>((done) => {
            answer = () => done(null);
          }),
      },
    });
    const user = await start();
    await user.keyboard('h');
    await user.keyboard('1');
    const check = await screen.findByRole('button', { name: 'Check for mail' });
    expect(check).toHaveAttribute('aria-busy', 'false');
    await user.click(check);
    expect(check).toHaveAttribute('aria-busy', 'true');
    answer();
    await waitFor(() => expect(check).toHaveAttribute('aria-busy', 'false'), { timeout: 3000 });
  }, 10_000);
});

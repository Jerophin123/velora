import { systemStatusQuery } from '@/lib/api/systemStatus';
import { useQuery } from '@tanstack/react-query';
import { AlarmClock, Command, House } from 'lucide-react';
import { useState, type CSSProperties } from 'react';
import { Glyph } from '@/components/ui/Glyph';
import { Button } from '@/components/ui/Button';
import { Kbd } from '@/components/ui/Kbd';
import { Segmented } from '@/components/ui/Segmented';
import { Switch } from '@/components/ui/Switch';
import { ConnectAccount } from '@/features/accounts/ConnectAccount';
import { IdentityForm } from '@/features/accounts/IdentityForm';
import { StatusLine } from '@/features/accounts/StatusLine';
import { DENSITIES, LAYOUTS, MAIL_NOTICES, START_SCREENS } from '@/features/settings/options';
import { Row } from '@/features/settings/Section';
import { useLayout } from '@/features/settings/useLayout';
import { useSettings, useUpdateSettings } from '@/features/settings/useSettings';
import { keyParts, useKeys } from '@/features/shortcuts/shortcuts';
import { accountsQuery } from '@/lib/api/mail';
import type { AccountInfo } from '@/types/generated/AccountInfo';
import type { SetupStep } from '@/types/generated/SetupStep';
import { AppPreview } from './AppPreview';
import { DoneBadge } from './DoneBadge';
import { Frame } from './Frame';
import { ThemeCards } from './ThemeCards';
import { VerifyStep } from './VerifyStep';
import { Welcome } from './Welcome';

/** First start. The step is stored, so closing the window loses nothing. */
export function SetupFlow({ step }: { step: SetupStep }) {
  const update = useUpdateSettings();
  const { data: accounts = [], isPending } = useQuery(accountsQuery);
  const [adding, setAdding] = useState(false);
  const { data: status } = useQuery(systemStatusQuery);
  const go = (setupStep: SetupStep) => {
    setAdding(false);
    // Someone new has no use for the news of this version, but for a tour of it.
    if (setupStep === 'done') {
      update({ setupStep, tourPending: true, seenVersion: status?.appVersion ?? '' });
    } else update({ setupStep });
  };

  if (step === 'welcome') {
    return <Welcome onStart={() => go('account')} onExplore={() => go('done')} />;
  }
  // Accounts decide what comes next. Reading them takes a frame or two.
  if (isPending) return null;

  // The account that was added last. The steps about it need one.
  const info = accounts.at(-1);
  const identity = info?.identities[0];
  if (step === 'account' || ((step === 'verify' || step === 'identity') && !identity)) {
    return <AccountStep accounts={accounts} adding={adding} onAdding={setAdding} go={go} />;
  }
  if (step === 'verify' && info) {
    return (
      <VerifyStep
        key={info.account.id}
        info={info}
        onBack={() => go('account')}
        onNext={() => go('identity')}
      />
    );
  }
  if (step === 'identity' && identity) {
    return (
      <Frame
        step="identity"
        title="How should people see you?"
        intro="Your name goes on every message you send from this account."
        footer={
          <>
            <Back onClick={() => go('verify')} />
            <span className="ml-auto" />
            <Button
              variant="ghost"
              onClick={() => {
                go('account');
                setAdding(true);
              }}
            >
              <Glyph name="plus" />
              Add another account
            </Button>
            <Button variant="ghost" onClick={() => go('appearance')}>
              <Glyph name="skip" />
              Skip
            </Button>
          </>
        }
      >
        <IdentityForm
          key={identity.id}
          identity={identity}
          action="Continue"
          canChoose={!identity.isDefault}
          onSaved={() => go('appearance')}
        />
      </Frame>
    );
  }
  if (step === 'appearance') {
    return (
      <AppearanceStep
        onBack={() => go(identity ? 'identity' : 'account')}
        onNext={() => go('workspace')}
      />
    );
  }
  if (step === 'workspace') {
    return <WorkspaceStep onBack={() => go('appearance')} onNext={() => go('complete')} />;
  }
  return (
    <CompleteStep
      accounts={accounts}
      onBack={() => go('workspace')}
      onConnect={() => go('account')}
      onEnter={() => go('done')}
    />
  );
}

const Back = ({ onClick }: { onClick: () => void }) => (
  <Button variant="ghost" className="-ml-3" onClick={onClick}>
    <Glyph name="back" />
    Back
  </Button>
);

interface AccountStepProps {
  accounts: AccountInfo[];
  adding: boolean;
  onAdding: (adding: boolean) => void;
  go: (step: SetupStep) => void;
}

function AccountStep({ accounts, adding, onAdding, go }: AccountStepProps) {
  if (!adding && accounts.length > 0) {
    return (
      <Frame
        step="account"
        title="Connected accounts"
        footer={
          <>
            <Back onClick={() => go('welcome')} />
            <span className="ml-auto" />
            <Button onClick={() => onAdding(true)}>
              <Glyph name="plus" />
              Add another
            </Button>
            <Button variant="primary" autoFocus onClick={() => go('verify')}>
              <Glyph name="forward" />
              Continue
            </Button>
          </>
        }
      >
        <Accounts accounts={accounts} />
      </Frame>
    );
  }
  return (
    <Frame
      step="account"
      title="Where is your email?"
      intro="Choose your provider. VELORA finds the settings and tests them before anything is stored."
    >
      <ConnectAccount
        direct
        onAdded={() => go('verify')}
        footer={
          <div className="mt-9 flex items-center justify-between">
            <Back onClick={() => (accounts.length > 0 ? onAdding(false) : go('welcome'))} />
            {accounts.length === 0 && (
              <Button variant="ghost" onClick={() => go('appearance')}>
                <Glyph name="skip" />
                Do this later
              </Button>
            )}
          </div>
        }
      />
    </Frame>
  );
}

const Accounts = ({ accounts }: { accounts: AccountInfo[] }) => (
  <ul aria-label="Accounts" className="divide-y divide-line border-y border-line">
    {accounts.map((info) => (
      <li key={info.account.id} className="py-3">
        <span className="block truncate font-medium">{info.account.email}</span>
        <span role="status">
          <StatusLine info={info} />
        </span>
      </li>
    ))}
  </ul>
);

interface StepProps {
  onBack: () => void;
  onNext: () => void;
}

const Footer = ({ onBack, onNext }: StepProps) => (
  <>
    <Back onClick={onBack} />
    <Button variant="primary" className="ml-auto" onClick={onNext}>
      <Glyph name="forward" />
      Continue
    </Button>
  </>
);

function AppearanceStep(props: StepProps) {
  const { density } = useSettings();
  const update = useUpdateSettings();
  const [layout, setLayout] = useLayout();
  return (
    <Frame
      step="appearance"
      title="Make it yours"
      intro="Everything changes as you choose it. “System” follows your computer, day and night."
      footer={<Footer {...props} />}
    >
      <ThemeCards />
      <div className="my-6">
        <Row label="Message list">
          {(id) => (
            <Segmented
              labelledBy={id}
              value={density}
              options={DENSITIES}
              onChange={(density) => update({ density })}
            />
          )}
        </Row>
        <Row label="Open messages">
          {(id) => (
            <Segmented labelledBy={id} value={layout} options={LAYOUTS} onChange={setLayout} />
          )}
        </Row>
      </div>
      <AppPreview height={300} />
    </Frame>
  );
}

const SWITCHES = [
  {
    name: 'smartInbox',
    label: 'Show kinds of mail above the inbox',
    hint: 'People, work, newsletters and more. Sorted on this computer, never moved.',
  },
  {
    name: 'followUpSuggestions',
    label: 'Suggest follow-ups',
    hint: 'Finds questions without an answer. You decide about each reminder.',
  },
  {
    name: 'keepRunning',
    label: 'Keep running when the window is closed',
    hint: 'Reminders and scheduled messages only work while VELORA is running.',
  },
] as const;

function WorkspaceStep(props: StepProps) {
  const settings = useSettings();
  const update = useUpdateSettings();
  const keys = useKeys();
  return (
    <Frame
      step="workspace"
      title="How do you like to work?"
      intro="All of this is optional and can be changed later in the settings."
      footer={<Footer {...props} />}
    >
      <Row label="When VELORA opens, show">
        {(id) => (
          <Segmented
            labelledBy={id}
            value={settings.startScreen}
            options={START_SCREENS}
            onChange={(startScreen) => update({ startScreen })}
          />
        )}
      </Row>
      <Row label="Announce new mail">
        {(id) => (
          <Segmented
            labelledBy={id}
            value={settings.notifications ? settings.notifyMail : 'none'}
            options={MAIL_NOTICES}
            onChange={(notifyMail) => update({ notifications: true, notifyMail })}
          />
        )}
      </Row>
      {SWITCHES.map(({ name, label, hint }) => (
        <Row key={name} label={label} hint={hint}>
          {(id) => (
            <Switch
              labelledBy={id}
              checked={settings[name]}
              onChange={(on) => update({ [name]: on })}
            />
          )}
        </Row>
      ))}
      <p className="mt-6 flex flex-wrap items-center gap-x-5 gap-y-2 text-small text-ink-soft">
        {(
          [
            ['Write', keys.compose],
            ['Archive', keys.archive],
            ['Next message', keys.next],
            ['All shortcuts', keys.shortcuts],
          ] as const
        ).map(([label, key]) => (
          <span key={label} className="flex items-center gap-1.5">
            {keyParts(key).map((part) => (
              <Kbd key={part}>{part}</Kbd>
            ))}
            {label}
          </span>
        ))}
      </p>
    </Frame>
  );
}

interface CompleteStepProps {
  accounts: AccountInfo[];
  onBack: () => void;
  onConnect: () => void;
  onEnter: () => void;
}

function CompleteStep({ accounts, onBack, onConnect, onEnter }: CompleteStepProps) {
  const { palette, followUp } = useKeys();
  const tips = [
    {
      icon: House,
      title: 'Command Centre',
      text: 'What needs you, across all accounts, on one page.',
      key: '',
    },
    {
      icon: AlarmClock,
      title: 'Remind me',
      text: 'Comes back to a message when an answer is due.',
      key: followUp,
    },
    {
      icon: Command,
      title: 'Do anything',
      text: 'Finds every action, mailbox and setting by name.',
      key: palette,
    },
  ];
  return (
    <Frame
      step="complete"
      title="Your workspace is ready"
      intro={
        accounts.length > 0
          ? 'Mail appears as it arrives, the newest first. You can start reading at once.'
          : 'No account is connected yet, so there is no mail to show. You can look around and connect one later.'
      }
      footer={
        <>
          <Back onClick={onBack} />
          <span className="ml-auto" />
          {accounts.length === 0 && (
            <Button onClick={onConnect}>
              <Glyph name="plus" />
              Connect an account
            </Button>
          )}
          <Button variant="primary" autoFocus onClick={onEnter}>
            <Glyph name="enter" />
            Enter VELORA
          </Button>
        </>
      }
    >
      <div className="mb-7">
        <DoneBadge />
      </div>
      {accounts.length > 0 && <Accounts accounts={accounts} />}
      <ul className="mt-7 flex flex-col gap-4">
        {tips.map(({ icon: Icon, title, text, key }, index) => (
          <li
            key={title}
            className="rise flex items-start gap-3.5"
            style={{ '--i': index, '--rise-after': '500ms' } as CSSProperties}
          >
            <Icon size={18} strokeWidth={1.75} className="mt-px shrink-0 text-accent" aria-hidden />
            <span className="min-w-0 flex-1">
              <span className="block font-medium">{title}</span>
              <span className="text-ink-soft">{text}</span>
            </span>
            <span className="flex gap-1">
              {keyParts(key).map((part) => (
                <Kbd key={part}>{part}</Kbd>
              ))}
            </span>
          </li>
        ))}
      </ul>
    </Frame>
  );
}

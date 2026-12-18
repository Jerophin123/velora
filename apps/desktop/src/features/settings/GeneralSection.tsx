import { useQuery, useQueryClient } from '@tanstack/react-query';
import { Glyph } from '@/components/ui/Glyph';
import { useState } from 'react';
import { Button } from '@/components/ui/Button';
import { Segmented } from '@/components/ui/Segmented';
import { Switch } from '@/components/ui/Switch';
import { Select } from '@/components/ui/TextField';
import { attempt } from '@/lib/api/attempt';
import { accountsQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { DENSITIES, LAYOUTS, READING_SIZES, THEMES, UNDO_SEND } from './options';
import { Row, Section } from './Section';
import { useLayout } from './useLayout';
import { useResetSettings, useSettings, useUpdateSettings } from './useSettings';

export function GeneralSection() {
  const settings = useSettings();
  const update = useUpdateSettings();
  const [layout, setLayout] = useLayout();
  const undo = String(settings.undoSendSeconds);
  const undoChoices = UNDO_SEND.some(({ value }) => value === undo)
    ? UNDO_SEND
    : [...UNDO_SEND, { value: undo, label: `${undo} seconds` }];
  return (
    <>
      <Section title="Appearance">
        <Row label="Theme">
          {(id) => (
            <Segmented
              labelledBy={id}
              value={settings.theme}
              options={THEMES}
              onChange={(theme) => update({ theme })}
            />
          )}
        </Row>
        <Row label="Message list" hint="Compact hides the preview line.">
          {(id) => (
            <Segmented
              labelledBy={id}
              value={settings.density}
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
        <Row label="Text of messages">
          {(id) => (
            <Segmented
              labelledBy={id}
              value={settings.readingSize}
              options={READING_SIZES}
              onChange={(readingSize) => update({ readingSize })}
            />
          )}
        </Row>
        <Row label="Collapse sidebar" hint="Shows icons only.">
          {(id) => (
            <Switch
              labelledBy={id}
              checked={settings.sidebarCollapsed}
              onChange={(sidebarCollapsed) => update({ sidebarCollapsed })}
            />
          )}
        </Row>
        <Row label="Reduce motion" hint="Your system preference is always respected.">
          {(id) => (
            <Switch
              labelledBy={id}
              checked={settings.reduceMotion}
              onChange={(reduceMotion) => update({ reduceMotion })}
            />
          )}
        </Row>
      </Section>

      <Section title="Sending">
        <DefaultAccountRow />
        <Row label="Time to undo" hint="A message waits this long before it really leaves.">
          {() => (
            <Select
              bare
              label="Time to undo"
              className="w-32"
              value={undo}
              options={undoChoices}
              onChange={(seconds) => update({ undoSendSeconds: Number(seconds) })}
            />
          )}
        </Row>
      </Section>

      <Section title="In the background">
        <Row
          label="Keep running when the window is closed"
          hint="Mail, reminders and scheduled messages keep working. VELORA stays in the tray."
        >
          {(id) => (
            <Switch
              labelledBy={id}
              checked={settings.keepRunning}
              onChange={(keepRunning) => update({ keepRunning })}
            />
          )}
        </Row>
        <AutostartRow hidden={settings.keepRunning} />
      </Section>

      <Section title="Defaults">
        <ResetRow />
      </Section>
    </>
  );
}

function DefaultAccountRow() {
  const client = useQueryClient();
  const { data: accounts = [] } = useQuery(accountsQuery);
  // The default account is the first one.
  const first = accounts[0];
  if (!first || accounts.length < 2) return null;
  return (
    <Row label="Write new messages from">
      {() => (
        <Select
          bare
          label="Write new messages from"
          className="w-52"
          value={first.account.id}
          options={accounts.map(({ account }) => ({ value: account.id, label: account.name }))}
          onChange={(id) =>
            void attempt(call('account_make_default', { id })).then(() =>
              refresh(client, 'accounts'),
            )
          }
        />
      )}
    </Row>
  );
}

function AutostartRow({ hidden }: { hidden: boolean }) {
  const client = useQueryClient();
  const queryKey = ['autostart'];
  const { data, error } = useQuery({ queryKey, queryFn: () => call('autostart_get') });
  return (
    <Row
      label="Start when I sign in to this computer"
      hint={error ? error.message : hidden ? 'Starts in the tray.' : undefined}
    >
      {(id) => (
        <Switch
          labelledBy={id}
          checked={data ?? false}
          onChange={(on) =>
            void attempt(call('autostart_set', { on })).then(() =>
              client.invalidateQueries({ queryKey }),
            )
          }
        />
      )}
    </Row>
  );
}

function ResetRow() {
  const reset = useResetSettings();
  const [confirming, setConfirming] = useState(false);
  return (
    <Row label="Restore default settings" hint="Accounts and mail are not affected.">
      {() =>
        confirming ? (
          <div className="flex gap-2">
            <Button variant="ghost" autoFocus onClick={() => setConfirming(false)}>
              Cancel
            </Button>
            <Button
              variant="danger"
              onClick={() => {
                reset.mutate();
                setConfirming(false);
              }}
            >
              <Glyph name="undo" busy={reset.isPending} />
              Restore defaults
            </Button>
          </div>
        ) : (
          <Button disabled={reset.isPending} onClick={() => setConfirming(true)}>
            <Glyph name="undo" />
            Restore…
          </Button>
        )
      }
    </Row>
  );
}

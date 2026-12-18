import { useQuery } from '@tanstack/react-query';
import { Glyph } from '@/components/ui/Glyph';
import { BellOff } from 'lucide-react';
import { Banner, TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Segmented } from '@/components/ui/Segmented';
import { Switch } from '@/components/ui/Switch';
import { attempt } from '@/lib/api/attempt';
import { accountsQuery } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { MAIL_NOTICES, NOTICE_ACTIONS } from './options';
import { Row, Section } from './Section';
import { useSettings, useUpdateSettings } from './useSettings';

const toTime = (minutes: number) =>
  `${String(Math.floor(minutes / 60)).padStart(2, '0')}:${String(minutes % 60).padStart(2, '0')}`;

function toMinutes(time: string): number | null {
  const [hours, minutes] = time.split(':').map(Number);
  return hours === undefined || minutes === undefined || Number.isNaN(hours + minutes)
    ? null
    : hours * 60 + minutes;
}

/** Shows an example, and says when Windows would not show anything. */
function Check() {
  const { data: allowed = null } = useQuery({
    queryKey: ['noticeState'],
    queryFn: () => call('notice_state'),
    // The person may come back from the settings of Windows.
    refetchOnWindowFocus: 'always',
  });
  return (
    <div className="flex flex-col gap-3 py-3">
      {allowed === false && (
        <Banner
          icon={BellOff}
          tone="danger"
          actions={
            <TextButton onClick={() => void attempt(call('notice_settings_open'))}>
              Open Windows settings
            </TextButton>
          }
        >
          Windows does not show notifications of VELORA. Switch them on there.
        </Banner>
      )}
      <div className="flex items-center gap-4">
        <p className="mr-auto text-small text-pretty text-ink-faint">
          If no example appears, check “Do not disturb” in Windows.
        </p>
        <Button onClick={() => void attempt(call('notice_test'))}>
          <Glyph name="bell" />
          Show an example
        </Button>
      </div>
    </div>
  );
}

export function NotificationsSection() {
  const settings = useSettings();
  const update = useUpdateSettings();
  const { data: accounts = [] } = useQuery(accountsQuery);
  const { mutedAccounts: muted, notifyActions: actions } = settings;
  const toggle = (
    name:
      | 'notifications'
      | 'notifyInFront'
      | 'keepRunning'
      | 'notifySound'
      | 'notifyFollowUps'
      | 'notifySent'
      | 'quietHours',
  ) =>
    function Toggle(id: string) {
      return (
        <Switch
          labelledBy={id}
          checked={settings[name]}
          onChange={(on) => update({ [name]: on })}
        />
      );
    };
  const time = (name: 'quietFrom' | 'quietUntil', label: string) => (
    <input
      type="time"
      aria-label={label}
      value={toTime(settings[name])}
      onChange={(event) => {
        const minutes = toMinutes(event.target.value);
        if (minutes !== null) update({ [name]: minutes });
      }}
      className="h-9 rounded-control border border-line-strong bg-transparent px-2 focus:border-accent focus:outline-none"
    />
  );
  return (
    <>
      <Section title="Notifications of the system">
        <Row label="Show notifications">{toggle('notifications')}</Row>
        {settings.notifications && (
          <>
            <Row label="New mail">
              {(id) => (
                <Segmented
                  labelledBy={id}
                  value={settings.notifyMail}
                  options={MAIL_NOTICES}
                  onChange={(notifyMail) => update({ notifyMail })}
                />
              )}
            </Row>
            {settings.notifyMail !== 'none' && (
              <>
                <Row
                  label="Also while VELORA is in front"
                  hint="Otherwise new mail only appears in the list while you work in VELORA."
                >
                  {toggle('notifyInFront')}
                </Row>
                <Row label="Play the mail sound of Windows">{toggle('notifySound')}</Row>
              </>
            )}
            <Row label="Follow-ups that are due">{toggle('notifyFollowUps')}</Row>
            <Row label="Scheduled messages that were sent">{toggle('notifySent')}</Row>
            <Row
              label="Keep running when the window is closed"
              hint="Nothing can be announced while VELORA is closed. With this it stays in the tray."
            >
              {toggle('keepRunning')}
            </Row>
            <Check />
          </>
        )}
      </Section>
      {settings.notifications && (
        <>
          {settings.notifyMail !== 'none' && (
            <Section title="Buttons on new mail in Windows">
              <p className="py-3 text-small text-pretty text-ink-faint">
                Two fit between the field to reply in and Dismiss. A third one replaces the first.
              </p>
              {NOTICE_ACTIONS.map(({ value, label }) => (
                <Row key={value} label={label}>
                  {(id) => (
                    <Switch
                      labelledBy={id}
                      checked={actions.includes(value)}
                      onChange={(on) =>
                        update({
                          notifyActions: on
                            ? [...actions, value].slice(-2)
                            : actions.filter((action) => action !== value),
                        })
                      }
                    />
                  )}
                </Row>
              ))}
            </Section>
          )}
          {accounts.length > 0 && (
            <Section title="New mail in">
              {accounts.map(({ account }) => (
                <Row key={account.id} label={account.name}>
                  {(id) => (
                    <Switch
                      labelledBy={id}
                      checked={!muted.includes(account.id)}
                      onChange={(on) =>
                        update({
                          mutedAccounts: on
                            ? muted.filter((id) => id !== account.id)
                            : [...muted, account.id],
                        })
                      }
                    />
                  )}
                </Row>
              ))}
            </Section>
          )}
          <Section title="Quiet hours">
            <Row label="Stay quiet at certain times">{toggle('quietHours')}</Row>
            {settings.quietHours && (
              <Row label="From and until">
                {() => (
                  <span className="flex items-center gap-2">
                    {time('quietFrom', 'Quiet from')}
                    <span className="text-ink-faint">to</span>
                    {time('quietUntil', 'Quiet until')}
                  </span>
                )}
              </Row>
            )}
          </Section>
          <p className="text-small text-pretty text-ink-faint">
            Messages that could not be sent and accounts that need a new sign-in are announced even
            during quiet hours and Focus Mode.
          </p>
        </>
      )}
    </>
  );
}

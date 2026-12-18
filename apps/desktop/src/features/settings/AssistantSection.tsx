import { useMutation, useQuery, useQueryClient } from '@tanstack/react-query';
import { Glyph } from '@/components/ui/Glyph';
import { ShieldCheck } from 'lucide-react';
import { useState } from 'react';
import { Banner, TextButton } from '@/components/ui/Banner';
import { Button } from '@/components/ui/Button';
import { Segmented } from '@/components/ui/Segmented';
import { Select, TextField } from '@/components/ui/TextField';
import { Origin } from '@/features/assistant/Origin';
import { attempt } from '@/lib/api/attempt';
import { assistantQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { useToasts } from '@/stores/toasts';
import type { AssistantMode } from '@/types/generated/AssistantMode';
import type { AssistantService } from '@/types/generated/AssistantService';
import type { SettingsPatch } from '@/types/generated/SettingsPatch';
import { Section } from './Section';
import { useSettings } from './useSettings';

const MODES: readonly { value: AssistantMode; label: string }[] = [
  { value: 'off', label: 'Off' },
  { value: 'local', label: 'On this computer' },
  { value: 'external', label: 'External service' },
];
interface Service {
  value: AssistantService;
  label: string;
  url: string;
  model: string;
  /** Where a key comes from, and what else there is to know. */
  note: string;
  keys: string | null;
}
const SERVICES: readonly Service[] = [
  {
    value: 'openRouter',
    label: 'OpenRouter',
    url: 'https://openrouter.ai/api/v1',
    model: 'openrouter/auto',
    note: 'One key for models of many companies. OpenRouter passes your text on to the company that runs the model. “openrouter/auto” lets it choose one.',
    keys: 'https://openrouter.ai/settings/keys',
  },
  {
    value: 'huggingFace',
    label: 'Hugging Face',
    url: 'https://router.huggingface.co/v1',
    model: '',
    note: 'Open models, run by several companies that Hugging Face passes your text on to. The token needs the permission “Make calls to Inference Providers”. Choose a model from the list.',
    keys: 'https://huggingface.co/settings/tokens',
  },
  {
    value: 'openAi',
    label: 'OpenAI or compatible',
    url: 'https://api.openai.com/v1',
    model: '',
    note: 'Also works with any other service that speaks the protocol of OpenAI. Change the address for that.',
    keys: null,
  },
  {
    value: 'anthropic',
    label: 'Anthropic',
    url: 'https://api.anthropic.com',
    model: 'claude-opus-5-5',
    note: 'The models named Claude.',
    keys: null,
  },
];
/** More than this is easier to filter than to scroll. */
const MANY_MODELS = 12;
const LOCAL_URL = 'http://localhost:11434/v1';

const NOTES: Record<AssistantMode, string> = {
  off: 'Nothing is sent anywhere, and the assistant is not shown. Sorting, priorities, reminders and the dates found in messages work without it.',
  local:
    'Uses a language model that runs on this computer, such as with Ollama or LM Studio. Text does not leave it.',
  external:
    'Text goes to the service you choose, under its terms, and only when you ask for something. You are asked once before the first time.',
};

/** Everything about the optional assistant. It is off until somebody turns it on. */
export function AssistantSection() {
  const client = useQueryClient();
  const settings = useSettings();
  const { data: status } = useQuery(assistantQuery);
  const { assistant: mode } = settings;
  const [url, setUrl] = useState(settings.assistantUrl);
  const [model, setModel] = useState(settings.assistantModel);
  const [key, setKey] = useState('');
  const [filter, setFilter] = useState('');
  const models = useMutation({ mutationFn: () => call('assistant_models') });
  const check = useMutation({
    mutationFn: () => call('assistant_ask', { task: { type: 'check' } }),
  });
  const service = SERVICES.find(({ value }) => value === settings.assistantService);
  const found = models.data?.filter((name) => name.toLowerCase().includes(filter.toLowerCase()));

  // The status depends on what is stored, so this waits for it.
  const save = async (patch: SettingsPatch) => {
    const saved = await attempt(call('settings_update', { patch }));
    if (saved) client.setQueryData(['settings'], saved);
    check.reset();
    if (patch.assistantUrl !== undefined) models.reset();
    await refresh(client, 'assistant');
  };
  const fill = (next: { url: string; model: string }, patch: SettingsPatch) => {
    setUrl(next.url);
    setModel(next.model);
    void save({ ...patch, assistantUrl: next.url, assistantModel: next.model });
  };
  const choose = (next: AssistantMode) => {
    if (next === 'off') void save({ assistant: next });
    else if (next === 'local') {
      fill({ url: LOCAL_URL, model: '' }, { assistant: next, assistantService: 'openAi' });
    } else fill(SERVICES[0]!, { assistant: next, assistantService: SERVICES[0]!.value });
  };
  const saveKey = async (value: string | null) => {
    if ((await attempt(call('assistant_key_set', { key: value }))) === undefined) return;
    setKey('');
    useToasts.getState().show(value ? 'Key stored.' : 'Key deleted.');
    await refresh(client, 'assistant');
  };

  return (
    <>
      <p className="mb-4 text-pretty text-ink-soft">
        The assistant can summarise conversations, write and reword emails, and work VELORA for you
        in a chat. It never sends, moves or deletes anything without your click.
      </p>
      <div className="mb-3">
        <Segmented label="Assistant" value={mode} options={MODES} onChange={choose} />
      </div>
      <p className="mb-7 text-small text-pretty text-ink-faint">{NOTES[mode]}</p>

      {mode !== 'off' && (
        <>
          <Section title="Connection">
            <div className="flex flex-col gap-4 py-4">
              {mode === 'external' && (
                <div>
                  <Select
                    label="Service"
                    value={settings.assistantService}
                    options={SERVICES}
                    onChange={(value) => {
                      const next = SERVICES.find((service) => service.value === value)!;
                      fill(next, { assistantService: value });
                    }}
                  />
                  {service && (
                    <p className="mt-1 text-small text-pretty text-ink-faint">
                      {service.note}{' '}
                      {service.keys && (
                        <TextButton
                          onClick={() => void attempt(call('link_open', { url: service.keys! }))}
                        >
                          Get a key
                        </TextButton>
                      )}
                    </p>
                  )}
                </div>
              )}
              <TextField
                label="Address"
                value={url}
                onChange={(event) => setUrl(event.target.value)}
                onBlur={() => url !== settings.assistantUrl && void save({ assistantUrl: url })}
                hint={
                  mode === 'local'
                    ? 'Only addresses on this computer are accepted here.'
                    : 'Only https addresses are accepted.'
                }
              />
              <form
                className="flex items-end gap-2"
                onSubmit={(event) => {
                  event.preventDefault();
                  void saveKey(key);
                }}
              >
                <TextField
                  label={mode === 'local' ? 'Key, if it needs one' : 'Key'}
                  type="password"
                  className="flex-1"
                  value={key}
                  placeholder={status?.hasKey ? 'A key is stored' : ''}
                  onChange={(event) => setKey(event.target.value)}
                />
                <Button type="submit" className="h-9" disabled={!key.trim()}>
                  <Glyph name="lock" />
                  Store
                </Button>
                {status?.hasKey && (
                  <Button variant="ghost" className="h-9" onClick={() => void saveKey(null)}>
                    <Glyph name="trash" />
                    Delete
                  </Button>
                )}
              </form>
              <p className="-mt-2 text-small text-ink-faint">
                Kept in your system’s credential store, only for this address. It is never shown
                again.
              </p>
              <div className="flex items-end gap-2">
                <TextField
                  label="Model"
                  className="flex-1"
                  value={model}
                  onChange={(event) => setModel(event.target.value)}
                  onBlur={() =>
                    model !== settings.assistantModel && void save({ assistantModel: model })
                  }
                />
                <Button className="h-9" disabled={models.isPending} onClick={() => models.mutate()}>
                  <Glyph name="list" busy={models.isPending} />
                  {models.isPending ? 'Asking…' : 'List models'}
                </Button>
              </div>
              {models.error && (
                <p role="alert" className="selectable text-small text-danger">
                  {models.error.message}
                </p>
              )}
              {models.data && (
                <div>
                  {models.data.length > MANY_MODELS && (
                    <TextField
                      label={`Find one of ${models.data.length} models`}
                      className="mb-2"
                      value={filter}
                      onChange={(event) => setFilter(event.target.value)}
                    />
                  )}
                  <ul
                    aria-label="Models"
                    className="max-h-48 overflow-y-auto rounded-box border border-line p-1"
                  >
                    {found?.length === 0 && (
                      <li className="px-2 py-1 text-ink-faint">
                        {models.data.length === 0
                          ? 'The service names no models.'
                          : 'No model has such a name.'}
                      </li>
                    )}
                    {found?.map((name) => (
                      <li key={name}>
                        <button
                          type="button"
                          aria-pressed={name === settings.assistantModel}
                          onClick={() => {
                            setModel(name);
                            void save({ assistantModel: name });
                          }}
                          className="w-full rounded-[10px] px-2 py-1 text-left font-mono text-small hover:bg-hover aria-pressed:bg-selected"
                        >
                          {name}
                        </button>
                      </li>
                    ))}
                  </ul>
                </div>
              )}
              <div className="flex flex-wrap items-center gap-3">
                <Button
                  disabled={check.isPending || !settings.assistantModel}
                  onClick={() => check.mutate()}
                >
                  <Glyph name="pulse" busy={check.isPending} />
                  {check.isPending ? 'Testing…' : 'Test the connection'}
                </Button>
                <p
                  role={check.error ? 'alert' : 'status'}
                  className={`selectable min-w-[20ch] flex-1 text-small ${check.error ? 'text-danger' : 'text-ink-faint'}`}
                >
                  {check.error
                    ? check.error.message
                    : check.data
                      ? `${check.data.model} answered. It is ready to use.`
                      : 'Asks the model for one word. None of your mail is sent.'}
                </p>
              </div>
            </div>
          </Section>
          {status && (
            <Section title="Privacy">
              <div className="flex flex-col gap-3 py-4">
                <p role="status">
                  {status.problem ?? <Origin local={status.local} origin={status.origin} />}
                </p>
                {!status.local &&
                  (status.needsConsent ? (
                    <p className="text-small text-ink-faint">
                      You have not agreed to send text to this address. VELORA asks when you first
                      use the assistant.
                    </p>
                  ) : (
                    <Banner
                      icon={ShieldCheck}
                      actions={
                        <TextButton onClick={() => void save({ assistantConsent: '' })}>
                          Withdraw
                        </TextButton>
                      }
                    >
                      You agreed to send text to {status.origin}.
                    </Banner>
                  ))}
                {!status.local && !status.needsChatConsent && (
                  <Banner
                    icon={ShieldCheck}
                    actions={
                      <TextButton onClick={() => void save({ assistantChatConsent: '' })}>
                        Withdraw
                      </TextButton>
                    }
                  >
                    You agreed that the chat may look through your mail with {status.origin}.
                  </Banner>
                )}
              </div>
            </Section>
          )}
        </>
      )}
    </>
  );
}

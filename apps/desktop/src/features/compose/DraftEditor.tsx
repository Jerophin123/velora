import { useQuery, useQueryClient } from '@tanstack/react-query';
import {
  AlarmClock,
  BadgeCheck,
  ChevronDown,
  LockKeyhole,
  Maximize2,
  Minimize2,
  Minus,
  Paperclip,
  PictureInPicture2,
  Sparkles,
  Trash2,
  Type,
  X,
} from 'lucide-react';
import { useEffect, useEffectEvent, useRef, useState } from 'react';
import { Button } from '@/components/ui/Button';
import { IconButton } from '@/components/ui/IconButton';
import { MenuItem, MenuLine } from '@/components/ui/Menu';
import { MenuButton } from '@/components/ui/MenuButton';
import { SendIcon } from '@/components/ui/SendIcon';
import { TimeMenu } from '@/components/ui/TimeMenu';
import { MOD_LABEL } from '@/constants/platform';
import { GenerateDialog } from '@/features/generate/GenerateDialog';
import { RewriteMenu } from '@/features/assistant/RewriteMenu';
import { useSettings } from '@/features/settings/useSettings';
import { attempt, messageOf } from '@/lib/api/attempt';
import { accountsQuery, keysQuery, refresh } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { fileSize, people, whenTime } from '@/lib/utilities/format';
import { followUpChoices } from '@/lib/utilities/times';
import type { Draft } from '@/types/generated/Draft';
import type { DraftContent } from '@/types/generated/DraftContent';
import { Autosave, type SaveState } from './autosave';
import { useCompose } from './composeStore';
import { RecipientField } from './RecipientField';
import { RichText, type RichTextHandle } from './RichText';
import { sendDraft } from './send';
import { replaceSignature, splitOwn, toParagraphs, toText } from './text';

const SAVE_NOTES: Record<SaveState, string> = {
  saved: 'Saved on this computer',
  waiting: 'Saving…',
  failed: 'Not saved',
};

interface DraftEditorProps {
  draft: Draft;
  large: boolean;
  /** Below the message it answers, which already names the subject. */
  inline: boolean;
}

const TITLES = {
  new: 'New message',
  reply: 'Reply',
  replyAll: 'Reply to all',
  forward: 'Forward',
} as const;

export function DraftEditor({ draft, large, inline }: DraftEditorProps) {
  const client = useQueryClient();
  const { undoSendSeconds, assistant } = useSettings();
  const { close, putAside, popOut, setLarge, forget, drops } = useCompose();
  const { data: accounts = [] } = useQuery(accountsQuery);
  const { data: keys = [] } = useQuery(keysQuery);
  // The editor owns the draft from here on. Later reads of it do not overwrite what is typed.
  const [content, setContent] = useState<DraftContent>(draft.content);
  const [attachments, setAttachments] = useState(draft.attachments);
  const [showCopies, setShowCopies] = useState(
    draft.content.cc.length + draft.content.bcc.length > 0,
  );
  const [plain, setPlain] = useState(draft.content.html === '' && draft.content.text !== '');
  const [saved, setSaved] = useState<SaveState>('saved');
  const [problem, setProblem] = useState<string | null>(draft.error);
  const [busy, setBusy] = useState(false);
  const [attaching, setAttaching] = useState(false);
  const [discarding, setDiscarding] = useState(false);
  const [edited, setEdited] = useState(false);
  const [generating, setGenerating] = useState(false);
  const rich = useRef<RichTextHandle>(null);
  const [autosave] = useState(
    () =>
      new Autosave<DraftContent>(
        (next) => call('draft_save', { id: draft.id, content: next }),
        setSaved,
      ),
  );

  const identities = accounts.flatMap((info) => info.identities);
  const identity = identities.find(({ id }) => id === content.identityId);

  const edit = (change: Partial<DraftContent>) => {
    const next = { ...content, ...change };
    setContent(next);
    setEdited(true);
    setProblem(null);
    autosave.schedule(next);
  };

  const leave = useEffectEvent(async () => {
    const { fresh } = useCompose.getState();
    if (fresh.includes(draft.id) && !edited && attachments.length === 0) {
      await attempt(call('draft_delete', { id: draft.id }));
      forget(draft.id);
    } else if (!(await autosave.flush())) return false;
    await refresh(client, 'drafts');
    return true;
  });
  useEffect(() => {
    useCompose.setState({ leave: () => leave() });
    const save = () => void autosave.flush();
    // Minimising or closing the window saves at once.
    document.addEventListener('visibilitychange', save);
    return () => document.removeEventListener('visibilitychange', save);
  }, [autosave]);

  const attach = async (command: 'draft_attach' | 'draft_attach_dropped') => {
    setAttaching(true);
    const changed = await attempt(call(command, { id: draft.id }));
    setAttaching(false);
    if (changed) setAttachments(changed.attachments);
  };
  const onDrop = useEffectEvent(() => void attach('draft_attach_dropped'));
  const seenDrops = useRef(drops);
  useEffect(() => {
    if (drops === seenDrops.current) return;
    seenDrops.current = drops;
    onDrop();
  }, [drops]);

  const send = async (at: number | null) => {
    setBusy(true);
    setProblem(null);
    try {
      if (!(await autosave.flush())) throw new Error('The message could not be saved.');
      await sendDraft(client, draft.id, at, undoSendSeconds);
    } catch (error) {
      setProblem(messageOf(error));
      setBusy(false);
    }
  };

  const discard = async () => {
    autosave.cancel();
    if ((await attempt(call('draft_delete', { id: draft.id }))) === undefined) return;
    forget(draft.id);
    await refresh(client, 'drafts');
  };

  const [own, rest] = splitOwn(
    plain ? content.text : content.html,
    identity?.signature ?? '',
    plain,
  );

  /** Puts a text in the place of what the person wrote. Signature and quote stay. */
  const replaceOwn = (text: string, change: Partial<DraftContent> = {}) => {
    if (plain) {
      const next = `${text.trim()}\n\n${rest.trimStart()}`.trimEnd();
      edit({ ...change, html: '', text: next });
      return;
    }
    const html = `${toParagraphs(text)}<p></p>${rest}`;
    edit({ ...change, html });
    rich.current?.replace(html);
  };

  const changeIdentity = (id: string) => {
    const next = identities.find((other) => other.id === id);
    if (!next) return;
    const html = replaceSignature(content.html, identity?.signature ?? '', next.signature);
    if (plain || html === content.html) edit({ identityId: id });
    else {
      edit({ identityId: id, html });
      rich.current?.replace(html);
    }
  };

  return (
    <div
      className="flex min-h-0 flex-1 flex-col"
      onKeyDown={(event) => {
        // Keys pressed in a dialog above the draft are not meant for it.
        if ((event.target as Element).closest('dialog')) return;
        if (event.key === 'Enter' && (event.ctrlKey || event.metaKey)) {
          event.preventDefault();
          if (!busy) void send(null);
        } else if (event.key === 'Escape') {
          event.preventDefault();
          event.stopPropagation();
          if (discarding) setDiscarding(false);
          else void close();
        }
      }}
    >
      <header className="flex items-center gap-1 py-2 pr-2 pl-5">
        <h2 className="mr-auto truncate font-semibold">
          {inline ? TITLES[draft.kind] : content.subject || 'New message'}
        </h2>
        <IconButton
          icon={large ? Minimize2 : Maximize2}
          label={large ? 'Smaller' : 'Larger'}
          onClick={() => setLarge(!large)}
        />
        {inline ? (
          <IconButton icon={PictureInPicture2} label="Open in a window" onClick={popOut} />
        ) : (
          <IconButton icon={Minus} label="Save and put aside" onClick={() => void putAside()} />
        )}
        <IconButton icon={X} label="Save and close" shortcut="Esc" onClick={() => void close()} />
      </header>

      {identities.length > 1 && (
        <div className="mx-5 flex items-center border-b border-line focus-within:border-accent">
          <label htmlFor="compose-from" className="w-16 shrink-0 text-ink-faint">
            From
          </label>
          <select
            id="compose-from"
            value={content.identityId}
            onChange={(event) => changeIdentity(event.target.value)}
            className="h-9 min-w-0 flex-1 bg-raised focus:outline-none"
          >
            {identities.map((option) => (
              <option key={option.id} value={option.id}>
                {option.name ? `${option.name} <${option.email}>` : option.email}
              </option>
            ))}
          </select>
        </div>
      )}
      <div className="relative">
        <RecipientField
          label="To"
          autoFocus={draft.content.to.length === 0}
          value={content.to}
          onChange={(to) => edit({ to })}
        />
        {!showCopies && (
          <button
            type="button"
            onClick={() => setShowCopies(true)}
            className="absolute top-1.5 right-5 rounded-control bg-raised px-1.5 py-0.5 text-small text-ink-faint hover:text-ink"
          >
            Cc, Bcc
          </button>
        )}
      </div>
      {showCopies && (
        <>
          <RecipientField label="Cc" value={content.cc} onChange={(cc) => edit({ cc })} />
          <RecipientField label="Bcc" value={content.bcc} onChange={(bcc) => edit({ bcc })} />
        </>
      )}
      <div
        hidden={inline}
        className="mx-5 flex items-center border-b border-line focus-within:border-accent [&[hidden]]:hidden"
      >
        <label htmlFor="compose-subject" className="w-16 shrink-0 text-ink-faint">
          Subject
        </label>
        <input
          id="compose-subject"
          type="text"
          autoComplete="off"
          value={content.subject}
          onChange={(event) => edit({ subject: event.target.value })}
          className="h-9 min-w-0 flex-1 bg-transparent focus:outline-none"
        />
      </div>

      {plain ? (
        <textarea
          aria-label="Message"
          value={content.text}
          onChange={(event) => edit({ html: '', text: event.target.value })}
          className="min-h-0 flex-1 resize-none bg-transparent px-5 py-4 font-mono focus:outline-none"
        />
      ) : (
        <RichText
          ref={rich}
          initial={content.html}
          autoFocus={draft.content.to.length > 0}
          onChange={(html) => edit({ html })}
        />
      )}

      {attaching && (
        <p role="status" className="px-5 pt-2 text-small text-ink-soft">
          Adding files…
        </p>
      )}
      {attachments.length > 0 && (
        <ul
          aria-label="Attachments"
          className="flex max-h-24 flex-wrap gap-2 overflow-y-auto px-5 py-2"
        >
          {attachments.map((file) => (
            <li
              key={file.id}
              className="flex h-7 max-w-[260px] items-center gap-2 rounded-control border border-line-strong pr-0.5 pl-2.5 text-small"
            >
              <span className="truncate">{file.name}</span>
              <span className="shrink-0 text-ink-faint">{fileSize(file.size)}</span>
              <button
                type="button"
                aria-label={`Remove ${file.name}`}
                onClick={() => {
                  const args = { id: draft.id, attachment: file.id };
                  void attempt(call('draft_detach', args)).then(
                    (changed) => changed && setAttachments(changed.attachments),
                  );
                }}
                className="grid size-6 place-items-center rounded-control hover:bg-hover"
              >
                <X size={13} aria-hidden />
              </button>
            </li>
          ))}
        </ul>
      )}
      {problem && (
        <p role="alert" className="selectable mx-5 my-2 border-l-4 border-danger pl-3 text-pretty">
          {problem}
        </p>
      )}

      <footer className="flex min-h-14 flex-wrap items-center gap-1 border-t border-line px-4 py-2.5">
        {discarding ? (
          <>
            <p role="alert" className="mr-auto">
              Delete this draft? This cannot be undone.
            </p>
            <Button variant="ghost" autoFocus onClick={() => setDiscarding(false)}>
              Keep it
            </Button>
            <Button variant="danger" onClick={() => void discard()}>
              Delete
            </Button>
          </>
        ) : (
          <>
            <Button
              variant="primary"
              disabled={busy || attaching}
              title={`${MOD_LABEL} Enter`}
              onClick={() => void send(null)}
            >
              {!busy && <SendIcon />}
              {busy ? 'Please wait…' : 'Send'}
            </Button>
            <MenuButton icon={ChevronDown} label="Send later" disabled={busy}>
              {(dismiss) => (
                <TimeMenu
                  action="Send"
                  onChoose={(at) => {
                    dismiss();
                    void send(at);
                  }}
                />
              )}
            </MenuButton>
            <IconButton
              icon={Paperclip}
              label="Attach files"
              disabled={attaching}
              onClick={() => void attach('draft_attach')}
            />
            <IconButton
              icon={Type}
              label="Formatting"
              aria-pressed={!plain}
              onClick={() => {
                if (plain) edit({ html: toParagraphs(content.text) || '<p></p>' });
                else edit({ html: '', text: toText(content.html) });
                setPlain(!plain);
              }}
              className="aria-pressed:text-accent"
            />
            <ReminderMenu at={content.followUpAt} onChange={(followUpAt) => edit({ followUpAt })} />
            {!content.encrypt && (
              <IconButton
                icon={Sparkles}
                label="Generate from a description"
                onClick={() => setGenerating(true)}
              />
            )}
            {assistant !== 'off' && !content.encrypt && (
              <RewriteMenu
                draftId={draft.id}
                text={plain ? own : toText(own)}
                onUse={(text) => replaceOwn(text)}
              />
            )}
            {keys.length > 0 && (
              <>
                <IconButton
                  icon={LockKeyhole}
                  label="Encrypt with OpenPGP"
                  aria-pressed={content.encrypt}
                  onClick={() => edit({ encrypt: !content.encrypt })}
                  className="aria-pressed:bg-selected aria-pressed:text-accent"
                />
                <IconButton
                  icon={BadgeCheck}
                  label="Sign with OpenPGP"
                  aria-pressed={content.sign}
                  onClick={() => edit({ sign: !content.sign })}
                  className="aria-pressed:bg-selected aria-pressed:text-accent"
                />
              </>
            )}
            <span role="status" className="mr-1 ml-auto truncate text-small text-ink-faint">
              {content.encrypt && 'Subject stays readable. '}
              {content.followUpAt !== null &&
                `Reminder ${whenTime(new Date(content.followUpAt))}. `}
              {SAVE_NOTES[saved]}
            </span>
            <IconButton icon={Trash2} label="Delete draft" onClick={() => setDiscarding(true)} />
          </>
        )}
      </footer>
      {generating && (
        <GenerateDialog
          recipient={people(content.to)}
          sender={identity?.name ?? ''}
          replaces={(plain ? own : toText(own)).trim() !== ''}
          onUse={(subject, text) =>
            // A subject that is already there was chosen by the person.
            replaceOwn(text, content.subject.trim() || !subject ? {} : { subject })
          }
          onClose={() => setGenerating(false)}
        />
      )}
    </div>
  );
}

/** Asks to be reminded when nobody has answered by then. */
function ReminderMenu({
  at,
  onChange,
}: {
  at: number | null;
  onChange: (at: number | null) => void;
}) {
  const [now] = useState(() => new Date());
  return (
    <MenuButton
      icon={AlarmClock}
      label="Remind me if nobody answers"
      className={at === null ? '' : 'bg-selected text-accent'}
    >
      {(dismiss) => {
        const choose = (next: number | null) => {
          dismiss();
          onChange(next);
        };
        return (
          <>
            {at !== null && (
              <>
                <MenuItem onSelect={() => choose(null)}>No reminder</MenuItem>
                <MenuLine />
              </>
            )}
            <TimeMenu action="Remind me" choices={followUpChoices(now)} onChoose={choose} />
          </>
        );
      }}
    </MenuButton>
  );
}

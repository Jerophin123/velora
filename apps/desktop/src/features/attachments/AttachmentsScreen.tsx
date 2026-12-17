import { useInfiniteQuery, useQuery } from '@tanstack/react-query';
import {
  Archive,
  CalendarDays,
  CloudDownload,
  Download,
  Eye,
  File,
  FileImage,
  FileSpreadsheet,
  FileText,
  Film,
  FolderOpen,
  Mail,
  Presentation,
  type LucideIcon,
} from 'lucide-react';
import { useDeferredValue, useState } from 'react';
import { useNavigation } from '@/app/router/navigation';
import { EmptyState } from '@/components/feedback/EmptyState';
import { ErrorState } from '@/components/feedback/ErrorState';
import { Waiting } from '@/components/feedback/Handoff';
import { Page } from '@/components/layout/Page';
import { Button } from '@/components/ui/Button';
import { IconButton } from '@/components/ui/IconButton';
import { SearchInput } from '@/components/ui/SearchInput';
import { Select } from '@/components/ui/TextField';
import { useActions } from '@/features/mail/useActions';
import { accountsQuery, attachmentsQuery } from '@/lib/api/mail';
import { fileSize, nameOf, shortTime } from '@/lib/utilities/format';
import { parseDay } from '@/lib/utilities/search';
import type { AttachmentEntry } from '@/types/generated/AttachmentEntry';
import type { AttachmentKind } from '@/types/generated/AttachmentKind';
import type { AttachmentSort } from '@/types/generated/AttachmentSort';
import { mayPreview, PreviewDialog, saveAttachments } from './preview';

const KINDS: readonly { value: AttachmentKind; label: string; icon: LucideIcon }[] = [
  { value: 'image', label: 'Pictures', icon: FileImage },
  { value: 'pdf', label: 'PDF', icon: FileText },
  { value: 'document', label: 'Documents', icon: FileText },
  { value: 'spreadsheet', label: 'Spreadsheets', icon: FileSpreadsheet },
  { value: 'presentation', label: 'Presentations', icon: Presentation },
  { value: 'archive', label: 'Archives', icon: Archive },
  { value: 'media', label: 'Sound and video', icon: Film },
  { value: 'calendar', label: 'Calendar', icon: CalendarDays },
  { value: 'other', label: 'Other files', icon: File },
];
const SORTS: readonly { value: AttachmentSort; label: string }[] = [
  { value: 'newest', label: 'Newest first' },
  { value: 'largest', label: 'Largest first' },
  { value: 'name', label: 'By name' },
];
const PERIODS = [
  { value: '', label: 'All time' },
  { value: '7d', label: 'Last 7 days' },
  { value: '1m', label: 'Last month' },
  { value: '1y', label: 'Last year' },
] as const;

/** The files of all messages. Opening one shows it here or saves it; nothing is ever started. */
export function AttachmentsScreen() {
  const { data: accounts = [] } = useQuery(accountsQuery);
  const [typed, setTyped] = useState('');
  const [kind, setKind] = useState<AttachmentKind | ''>('');
  const [accountId, setAccountId] = useState('');
  const [period, setPeriod] = useState<(typeof PERIODS)[number]['value']>('');
  const [sort, setSort] = useState<AttachmentSort>('newest');
  const [now] = useState(() => new Date());
  const search = useDeferredValue(typed.trim());
  const { data, error, refetch, hasNextPage, fetchNextPage, isFetchingNextPage } = useInfiniteQuery(
    attachmentsQuery({
      search,
      kind: kind || null,
      accountId: accountId || null,
      sender: null,
      threadId: null,
      since: period ? parseDay(period, now) : null,
      before: null,
      sort,
      limit: 60,
    }),
  );
  const files = data?.pages.flat() ?? [];
  return (
    <Page wide title="Attachments" intro="Files from the messages of all your accounts.">
      <div className="mb-6 flex flex-wrap gap-3">
        <SearchInput
          label="File, subject or sender"
          value={typed}
          onChange={setTyped}
          className="min-w-[200px] flex-1"
        />
        <Select
          bare
          label="Kind"
          className="w-44"
          value={kind}
          options={[{ value: '', label: 'All kinds' }, ...KINDS]}
          onChange={setKind}
        />
        <Select
          bare
          label="Period"
          className="w-36"
          value={period}
          options={PERIODS}
          onChange={setPeriod}
        />
        {accounts.length > 1 && (
          <Select
            bare
            label="Account"
            className="w-44"
            value={accountId}
            options={[
              { value: '', label: 'All accounts' },
              ...accounts.map(({ account }) => ({ value: account.id, label: account.name })),
            ]}
            onChange={setAccountId}
          />
        )}
        <Select
          bare
          label="Order"
          className="w-36"
          value={sort}
          options={SORTS}
          onChange={setSort}
        />
      </div>
      {error ? (
        <ErrorState
          title="Attachments could not be read"
          message={error.message}
          onRetry={() => void refetch()}
        />
      ) : !data ? (
        <Waiting rows={8} tall />
      ) : files.length === 0 ? (
        <EmptyState
          icon={FolderOpen}
          title={search || kind || period || accountId ? 'No matches' : 'No attachments yet'}
        />
      ) : (
        <ul aria-label="Files" className="divide-y divide-line border-y border-line empty:hidden">
          {files.map((file, index) => (
            <AttachmentRow key={`${file.messageId}/${file.id ?? index}`} file={file} />
          ))}
        </ul>
      )}
      {hasNextPage && (
        <Button className="mt-5" disabled={isFetchingNextPage} onClick={() => void fetchNextPage()}>
          Show more
        </Button>
      )}
    </Page>
  );
}

export function AttachmentRow({ file, plain = false }: { file: AttachmentEntry; plain?: boolean }) {
  const { showId } = useActions();
  const openPerson = useNavigation((state) => state.openPerson);
  const [shown, setShown] = useState(false);
  const kind = KINDS.find(({ value }) => value === file.kind);
  const { id } = file;
  const here = id !== null;
  return (
    <li className="flex items-center gap-3 py-2">
      {kind && (
        <kind.icon size={18} strokeWidth={1.5} className="shrink-0 text-accent" aria-hidden />
      )}
      <div className="min-w-0 flex-1">
        <p className="flex items-baseline gap-2">
          <span className="truncate font-medium">{file.name}</span>
          <span className="shrink-0 text-small text-ink-faint">{fileSize(file.size)}</span>
        </p>
        <p className="flex gap-1.5 text-small text-ink-faint">
          {!plain && (
            <button
              type="button"
              onClick={() => openPerson(file.from.email)}
              className="max-w-[40%] shrink-0 truncate hover:text-ink hover:underline"
            >
              {nameOf(file.from)}
            </button>
          )}
          <span className="truncate">{file.subject || 'No subject'}</span>
          <span className="ml-auto shrink-0">
            {shortTime(new Date(file.receivedAt), new Date())}
          </span>
        </p>
      </div>
      <span className="flex shrink-0 items-center">
        {here ? (
          <>
            {mayPreview(file.name) && (
              <IconButton
                icon={Eye}
                label={`Look at ${file.name}`}
                onClick={() => setShown(true)}
              />
            )}
            <IconButton
              icon={Download}
              label={`Save ${file.name}`}
              onClick={() => void saveAttachments([id])}
            />
          </>
        ) : (
          <IconButton
            icon={CloudDownload}
            label={`Not on this computer yet. Open the message to download ${file.name}`}
            onClick={() => void showId(file.messageId)}
          />
        )}
        <IconButton
          icon={Mail}
          label={`Open the message with ${file.name}`}
          onClick={() => void showId(file.messageId)}
        />
      </span>
      {shown && id && <PreviewDialog id={id} name={file.name} onClose={() => setShown(false)} />}
    </li>
  );
}

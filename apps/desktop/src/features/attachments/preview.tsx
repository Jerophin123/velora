import { useQuery } from '@tanstack/react-query';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import { attempt } from '@/lib/api/attempt';
import { attachmentPreviewQuery } from '@/lib/api/mail';
import { call } from '@/lib/tauri/bridge';
import { useToasts } from '@/stores/toasts';

/** Whether the core may be able to show a file. It decides by the content, not by the name. */
export const mayPreview = (name: string) =>
  /\.(png|jpe?g|gif|webp|bmp|txt|md|csv|log|ics|json|xml|ya?ml|toml|ini)$/i.test(name);

export async function saveAttachments(ids: string[]) {
  const [only] = ids;
  if (!only) return;
  const work =
    ids.length === 1 ? call('attachment_save', { id: only }) : call('attachments_save', { ids });
  if (await attempt(work)) useToasts.getState().show('Saved.');
}

/** Pictures and plain text, drawn by VELORA itself. Nothing is handed to another program. */
export function PreviewDialog(props: { id: string; name: string; onClose: () => void }) {
  const { data, error } = useQuery(attachmentPreviewQuery(props.id));
  return (
    <Dialog title={props.name} wide onClose={props.onClose}>
      <div className="grid max-h-[60vh] min-h-32 place-items-center overflow-auto rounded-control bg-hover">
        {error && <p role="alert">{error.message}</p>}
        {data?.type === 'picture' && (
          <img src={data.url} alt={props.name} className="max-h-[60vh] max-w-full object-contain" />
        )}
        {data?.type === 'text' && (
          <pre className="selectable h-full w-full p-4 font-mono text-small wrap-anywhere whitespace-pre-wrap">
            {data.text}
            {data.cut && '\n\n(The file goes on. Save it to see everything.)'}
          </pre>
        )}
        {data?.type === 'none' && (
          <p className="p-6 text-center text-pretty text-ink-soft">
            VELORA does not show this kind of file. Save it to open it with a program you trust.
          </p>
        )}
      </div>
      <div className="mt-4 flex justify-end">
        <Button onClick={() => void saveAttachments([props.id])}>Save as…</Button>
      </div>
    </Dialog>
  );
}

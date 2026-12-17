import { useQuery } from '@tanstack/react-query';
import { Dialog } from '@/components/ui/Dialog';
import { call } from '@/lib/tauri/bridge';

/** The technical part of a message, for judging where it really came from. */
export function HeadersDialog({ id, onClose }: { id: string; onClose: () => void }) {
  const { data, error } = useQuery({
    queryKey: ['message', id, 'headers'],
    queryFn: () => call('message_headers', { id }),
  });
  return (
    <Dialog title="Message headers" wide onClose={onClose}>
      {error ? (
        <p role="alert">{error.message}</p>
      ) : (
        <pre
          tabIndex={0}
          className="selectable max-h-[60vh] overflow-auto font-mono text-micro whitespace-pre-wrap wrap-anywhere"
        >
          {data ?? 'Reading…'}
        </pre>
      )}
    </Dialog>
  );
}

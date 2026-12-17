import { useQuery } from '@tanstack/react-query';
import { Button } from '@/components/ui/Button';
import { Dialog } from '@/components/ui/Dialog';
import { attempt } from '@/lib/api/attempt';
import { call } from '@/lib/tauri/bridge';
import { nameOf } from '@/lib/utilities/format';
import type { Address } from '@/types/generated/Address';

/** Shows where a sender's own links lead before anything is opened. */
export function UnsubscribeDialog({ sender, onClose }: { sender: Address; onClose: () => void }) {
  const { data, error } = useQuery({
    queryKey: ['newsletters', 'links', sender.email],
    queryFn: () => call('newsletter_links', { sender: sender.email }),
  });
  const open = (url: string) => {
    onClose();
    void attempt(call('link_open', { url }));
  };
  return (
    <Dialog title={`Unsubscribe from ${nameOf(sender)}`} wide onClose={onClose}>
      <p className="mb-4 text-pretty text-ink-soft">
        {nameOf(sender)} names these ways to unsubscribe. VELORA opens the one you choose, and you
        finish it there. VELORA cannot tell whether the sender really stops writing. If you do not
        know this sender, mark the message as spam instead.
      </p>
      {error && <p role="alert">{error.message}</p>}
      {data?.length === 0 && <p>No usable way to unsubscribe was found.</p>}
      <ul className="flex flex-col gap-2">
        {data?.map((url) => {
          const mail = url.startsWith('mailto:');
          const target = mail ? url.slice(7).split('?')[0] : hostOf(url);
          return (
            <li key={url} className="flex items-center gap-3 rounded-control bg-hover p-3">
              <span className="min-w-0 flex-1">
                <span className="block font-medium">
                  {mail ? 'Write to ' : 'Website '}
                  {target}
                </span>
                <span className="selectable block truncate text-small text-ink-faint">{url}</span>
              </span>
              <Button onClick={() => open(url)}>{mail ? 'Open a draft' : 'Open in browser'}</Button>
            </li>
          );
        })}
      </ul>
    </Dialog>
  );
}

const hostOf = (url: string) => (URL.canParse(url) ? new URL(url).host : url);

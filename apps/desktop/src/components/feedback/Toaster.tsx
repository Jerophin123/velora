import { clsx } from 'clsx';
import { useEffect, useRef } from 'react';
import { useCompose } from '@/features/compose/composeStore';
import { usePresence } from '@/hooks/usePresence';
import { useToasts } from '@/stores/toasts';

export function Toaster() {
  const { toast, dismiss } = useToasts();
  // The button that sends a message is at the bottom too.
  const writing = useCompose((state) => state.activeId !== null);
  // So are the buttons that answer a message.
  const open = useCompose((state) => state.place !== null);
  const place = useRef<HTMLDivElement>(null);
  const { shown, leaving } = usePresence(toast, 160);

  useEffect(() => {
    if (!toast) return;
    // Shown again for each toast, to stay above a dialog that opened in the meantime.
    const element = place.current;
    if (element?.matches(':popover-open')) element.hidePopover();
    element?.showPopover();
    const timer = window.setTimeout(dismiss, toast.duration);
    return () => window.clearTimeout(timer);
  }, [toast, dismiss]);

  return (
    <div
      ref={place}
      popover="manual"
      role="status"
      className={clsx(
        'pointer-events-none fixed inset-x-0 top-auto m-0 w-full justify-center overflow-visible bg-transparent open:flex',
        writing ? 'bottom-32' : open ? 'bottom-20' : 'bottom-6',
      )}
    >
      {shown && (
        <div
          key={shown.id}
          data-leaving={leaving || undefined}
          className={clsx(
            'toast-in pointer-events-auto flex min-h-10 max-w-[min(480px,90vw)] items-center gap-4 glass-ink rounded-control bg-ink px-4 py-2 text-sheet shadow-float',
            shown.tone === 'danger' && 'border-l-4 border-danger',
          )}
        >
          {shown.message}
          {shown.action && (
            <button
              type="button"
              className="shrink-0 font-semibold underline underline-offset-3"
              onClick={() => {
                shown.action?.run();
                dismiss();
              }}
            >
              {shown.action.label}
            </button>
          )}
        </div>
      )}
    </div>
  );
}

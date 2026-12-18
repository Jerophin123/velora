import { clsx } from 'clsx';
import { X } from 'lucide-react';
import { useEffect, useId, useRef, type ReactNode } from 'react';
import { IconButton } from './IconButton';

interface DialogProps {
  title: string;
  wide?: boolean;
  onClose: () => void;
  children: ReactNode;
}

/** Modal dialog. Render it only while open; the browser handles focus trapping and Escape. */
export function Dialog({ title, wide = false, onClose, children }: DialogProps) {
  const titleId = useId();
  const dialog = useRef<HTMLDialogElement>(null);
  const pressedOutside = useRef(false);

  useEffect(() => {
    const element = dialog.current;
    element?.showModal();
    return () => element?.close();
  }, []);

  return (
    <dialog
      ref={dialog}
      aria-labelledby={titleId}
      onCancel={(event) => {
        // File inputs and nested dialogs send their own cancel events up here.
        if (event.target !== event.currentTarget) return;
        event.preventDefault();
        onClose();
      }}
      // Selecting text and letting go outside must not close it.
      onPointerDown={(event) => {
        pressedOutside.current = event.target === event.currentTarget;
      }}
      onClick={(event) => {
        if (event.target === event.currentTarget && pressedOutside.current) onClose();
      }}
      className={clsx(
        'dialog-in m-auto max-h-[calc(100vh-32px)] glass rounded-panel bg-raised text-ink shadow-float backdrop:bg-[#0b0e1366] backdrop:backdrop-blur-[3px]',
        wide ? 'w-[min(600px,calc(100vw-32px))]' : 'w-[min(440px,calc(100vw-32px))]',
      )}
    >
      <div className="p-5">
        <header className="mb-4 flex items-center justify-between">
          <h2 id={titleId} className="text-read font-semibold">
            {title}
          </h2>
          <IconButton icon={X} label="Close" onClick={onClose} className="-mr-2" />
        </header>
        {children}
      </div>
    </dialog>
  );
}

import { useEffect, useId, useRef, type ReactNode } from 'react';
import { CloseIcon } from './Icons';

interface ModalDialogProps {
  open: boolean;
  title: string;
  onClose: () => void;
  children: ReactNode;
}

export function ModalDialog({ open, title, onClose, children }: ModalDialogProps) {
  const dialogRef = useRef<HTMLDialogElement | null>(null);
  const titleId = useId();

  useEffect(() => {
    const el = dialogRef.current;
    if (!el) return;

    if (open && !el.open) {
      el.showModal();
    } else if (!open && el.open) {
      el.close();
    }
  }, [open]);

  function handleDialogClose() {
    const el = dialogRef.current;
    if (el) {
      el.returnValue = '';
    }
    onClose();
  }

  function handleBackdropClick(event: React.MouseEvent<HTMLDialogElement>) {
    const el = dialogRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const inside =
      event.clientX >= rect.left &&
      event.clientX <= rect.right &&
      event.clientY >= rect.top &&
      event.clientY <= rect.bottom;
    if (!inside) {
      el.close();
    }
  }

  return (
    <dialog
      ref={dialogRef}
      className="achlys-dialog"
      aria-labelledby={titleId}
      onClose={handleDialogClose}
      onClick={handleBackdropClick}
    >
      <div className="p-5 flex flex-col gap-4">
        <div
          className="flex items-center justify-between gap-3 pb-3"
          style={{ borderBottom: '1px solid var(--border-subtle)' }}
        >
          <h1 id={titleId} className="text-base font-semibold m-0">
            {title}
          </h1>
          <button
            type="button"
            onClick={() => dialogRef.current?.close()}
            aria-label={`Close ${title}`}
            className="btn-secondary min-h-[44px] min-w-[44px] px-2.5"
          >
            <CloseIcon />
          </button>
        </div>
        <div>{children}</div>
      </div>
    </dialog>
  );
}

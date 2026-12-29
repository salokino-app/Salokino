import { useEffect, useId, useRef, useState } from 'react';
import { Announcer } from '../Announcer';
import { useModalDialog } from '../nav/useModalDialog';

const REMINDER = 'Write the code down, then choose “I wrote it down”.';

/**
 * Shows a new recovery code, which cannot be read again. Losing it can lose
 * admin access, so only the explicit button closes it: neither Back nor a
 * stray Enter does.
 */
export function RecoveryCode({
  code,
  onClose,
}: {
  code: string;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const text = useRef<HTMLParagraphElement>(null);
  const [reminders, setReminders] = useState(0);
  const { show, close } = useModalDialog(dialog, () =>
    setReminders(count => count + 1),
  );
  const id = useId();

  // The explanation gets the focus, so it is read before any button is reached.
  useEffect(() => {
    if (dialog.current?.open) return;
    show();
    text.current?.focus();
  }, [show]);

  return (
    <dialog
      ref={dialog}
      className="a11y__dialog"
      aria-labelledby={id + '-title'}
      aria-describedby={id + '-text'}
      onCancel={event => event.preventDefault()}
    >
      <h2 id={id + '-title'}>Recovery code</h2>
      <p ref={text} id={id + '-text'} tabIndex={-1}>
        Write it down and keep it safe:{' '}
        <strong aria-hidden="true">{code}</strong>
        {/* Letter by letter, so a screen reader does not guess words. */}
        <span className="visually-hidden">{code.split('').join(' ')}</span>. It
        replaces a forgotten admin PIN once, and is not shown again.
      </p>
      {reminders > 0 && <p>{REMINDER}</p>}
      <Announcer id={reminders} message={reminders > 0 ? REMINDER : ''} />
      <div className="a11y__actions">
        <button
          type="button"
          onClick={() => {
            close();
            onClose();
          }}
        >
          I wrote it down
        </button>
      </div>
    </dialog>
  );
}

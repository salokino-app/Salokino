import { useEffect, useRef, useState, type ReactNode } from 'react';
import { errorMessage } from '../api/secrets';
import { TextField } from '../input/TextField';
import { useModalDialog } from '../nav/useModalDialog';

export interface Field {
  label: string;
  kind?: 'text' | 'password' | 'pin';
}

/**
 * A modal form for the remote or the keyboard. It opens when mounted; a
 * rejected `onSubmit` shows its message and keeps it open. Without fields it
 * asks for a confirmation, with Cancel focused first.
 */
export function FormDialog({
  title,
  description,
  fields = [],
  submitLabel,
  onSubmit,
  onClose,
  extra,
  children,
}: {
  title: string;
  description?: string;
  fields?: Field[];
  submitLabel: string;
  onSubmit: (values: string[]) => Promise<unknown>;
  onClose: () => void;
  /** Another way out, shown beside Cancel. */
  extra?: { label: string; onClick: () => void };
  /** Choices shown above the fields. */
  children?: ReactNode;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const { show, close } = useModalDialog(dialog);
  const [values, setValues] = useState(() => fields.map(() => ''));
  const [error, setError] = useState({ attempt: 0, message: '' });
  const [busy, setBusy] = useState(false);

  // Showing an open dialog again would forget which element opened it.
  useEffect(() => {
    if (!dialog.current?.open) show();
  }, [show]);

  // Both `finish` and the close event of the dialog report the closing.
  const closed = useRef(false);
  const report = () => {
    if (closed.current) return;
    closed.current = true;
    onClose();
  };
  const finish = () => {
    close();
    report();
  };
  const submit = () => {
    if (busy) return;
    setBusy(true);
    onSubmit(values)
      .then(finish)
      .catch((reason: unknown) => {
        setBusy(false);
        setError(previous => ({
          attempt: previous.attempt + 1,
          message: errorMessage(reason),
        }));
      });
  };

  return (
    <dialog
      ref={dialog}
      className="a11y__dialog"
      aria-label={title}
      onClose={report}
    >
      <h2>{title}</h2>
      {description && <p>{description}</p>}
      {children}
      {fields.map((field, index) => (
        <TextField
          key={field.label}
          label={field.label}
          kind={field.kind}
          value={values[index]}
          onChange={value =>
            setValues(current =>
              current.map((old, i) => (i === index ? value : old)),
            )
          }
          attempt={error.attempt}
          // One announcement, under the last field.
          error={index === fields.length - 1 ? error.message : undefined}
        />
      ))}
      {fields.length === 0 && error.message && (
        <p role="alert" className="a11y__error">
          {error.message}
        </p>
      )}
      <div className="a11y__actions">
        <button type="button" onClick={finish}>
          Cancel
        </button>
        {extra && (
          <button
            type="button"
            onClick={() => {
              finish();
              extra.onClick();
            }}
          >
            {extra.label}
          </button>
        )}
        <button type="button" aria-busy={busy} onClick={submit}>
          {submitLabel}
        </button>
      </div>
    </dialog>
  );
}

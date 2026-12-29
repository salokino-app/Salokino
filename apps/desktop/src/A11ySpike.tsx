import { useRef, useState, type FormEvent } from 'react';
import { TextField } from './input/TextField';
import { Announcer } from './Announcer';
import { useModalDialog } from './nav/useModalDialog';

interface SourceForm {
  address: string;
  username: string;
  password: string;
  pin: string;
}

type Errors = Partial<Record<keyof SourceForm, string>>;

const EMPTY: SourceForm = { address: '', username: '', password: '', pin: '' };

/** Validates the "add a network source" form. */
export function validate(form: SourceForm): Errors {
  const errors: Errors = {};
  if (!/^smb:\/\/[^/\s]+\/\S+$/.test(form.address.trim())) {
    errors.address = 'Enter an address such as smb://nas/films.';
  }
  if (!/^\d{4}$/.test(form.pin)) {
    errors.pin = 'The PIN must have 4 digits.';
  }
  return errors;
}

const FIELDS = [
  { name: 'address', label: 'Share address', kind: 'text' },
  { name: 'username', label: 'Username', kind: 'text' },
  { name: 'password', label: 'Password', kind: 'password' },
  { name: 'pin', label: 'Parental PIN', kind: 'pin' },
] as const;

/**
 * Spike for #43: the interface patterns a screen reader must announce in
 * fullscreen (focus changes, a modal dialog, a form and its errors).
 */
export function A11ySpike() {
  const dialog = useRef<HTMLDialogElement>(null);
  const submitButton = useRef<HTMLButtonElement>(null);
  const modal = useModalDialog(dialog);
  const [form, setForm] = useState<SourceForm>(EMPTY);
  const [errors, setErrors] = useState<Errors>({});
  const [saved, setSaved] = useState('');
  // Bumped on each submit so the same message is announced again.
  const [attempt, setAttempt] = useState(0);

  const open = () => {
    setSaved('');
    setForm(EMPTY);
    setErrors({});
    modal.show();
  };

  const submit = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    const found = validate(form);
    setErrors(found);
    setAttempt(n => n + 1);
    const first = FIELDS.find(field => found[field.name]);
    if (first) {
      document.getElementById(`source-${first.name}`)?.focus();
      return;
    }
    modal.close();
    setForm(EMPTY);
    setSaved(`Source ${form.address.trim()} added.`);
  };

  const errorCount = Object.keys(errors).length;

  return (
    <section className="a11y" aria-labelledby="library-heading">
      <h2 id="library-heading">Library</h2>
      <nav aria-label="Library sections">
        <ul className="a11y__menu">
          {['Films', 'Series', 'Music', 'Podcasts'].map(label => (
            <li key={label}>
              <button type="button" data-nav-id={label} data-label={label}>
                {label}
              </button>
            </li>
          ))}
          <li>
            <button
              type="button"
              data-nav-id="add-source"
              data-label="Add a network source"
              onClick={open}
            >
              Add a network source
            </button>
          </li>
        </ul>
      </nav>
      <Announcer message={saved} id={attempt} className="a11y__status" />

      <dialog
        ref={dialog}
        className="a11y__dialog"
        aria-labelledby="source-title"
      >
        <form onSubmit={submit} noValidate>
          <h2 id="source-title">Add a network source</h2>
          <Announcer
            role="alert"
            className="a11y__error"
            id={attempt}
            message={
              errorCount === 0
                ? ''
                : errorCount === 1
                  ? '1 field needs attention.'
                  : `${errorCount} fields need attention.`
            }
          />
          {FIELDS.map(({ name, label, kind }) => (
            <TextField
              key={name}
              id={`source-${name}`}
              label={label}
              kind={kind}
              value={form[name]}
              error={errors[name]}
              attempt={attempt}
              onConfirm={
                kind === 'pin' ? () => submitButton.current?.focus() : undefined
              }
              onChange={value => {
                setForm(previous => ({ ...previous, [name]: value }));
                if (errors[name])
                  setErrors(previous => {
                    const next = { ...previous };
                    delete next[name];
                    return next;
                  });
              }}
            />
          ))}
          <div className="a11y__actions">
            <button type="button" onClick={modal.close}>
              Cancel
            </button>
            <button ref={submitButton} type="submit">
              Add source
            </button>
          </div>
        </form>
      </dialog>
    </section>
  );
}

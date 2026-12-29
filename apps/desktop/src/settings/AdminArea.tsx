import { useCallback, useEffect, useState, type ReactNode } from 'react';
import { Announcer } from '../Announcer';
import { authSignIn, authStatus, type AuthStatus } from '../api/auth';
import { errorMessage } from '../api/secrets';
import { FormDialog } from './FormDialog';

/**
 * Admin sections, shown once the PIN is entered. Rust checks every operation
 * again; this only avoids offering what would be refused.
 */
export function AdminArea({
  hasPin,
  children,
}: {
  hasPin: boolean;
  children: ReactNode;
}) {
  const [status, setStatus] = useState<AuthStatus | null>(null);
  const [asking, setAsking] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState({ id: 0, message: '' });

  const refresh = useCallback(() => {
    authStatus()
      .then(setStatus)
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }, []);
  // A new PIN ends the session: ask again whether one is open.
  useEffect(refresh, [refresh, hasPin]);

  return (
    <>
      {status?.signedIn ? (
        children
      ) : (
        <section aria-label="Admin settings">
          <h3>Admin settings</h3>
          {hasPin ? (
            <button type="button" onClick={() => setAsking(true)}>
              Unlock admin settings
            </button>
          ) : (
            <p>Lock your profile with a PIN to manage this media centre.</p>
          )}
        </section>
      )}
      {asking && (
        <FormDialog
          title="Enter the admin PIN"
          fields={[{ label: 'PIN', kind: 'pin' }]}
          submitLabel="Unlock"
          onClose={() => setAsking(false)}
          onSubmit={async ([pin]) => {
            await authSignIn(pin);
            setNotice(previous => ({
              id: previous.id + 1,
              message: 'Admin settings unlocked.',
            }));
            refresh();
          }}
        />
      )}
      {error && (
        <Announcer
          id={0}
          role="alert"
          className="settings__error"
          message={error}
        />
      )}
      <Announcer {...notice} />
    </>
  );
}

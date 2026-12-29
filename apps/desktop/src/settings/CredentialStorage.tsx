import { useCallback, useEffect, useState } from 'react';
import { Announcer } from '../Announcer';
import {
  errorMessage,
  secretsStatus,
  vaultCreate,
  vaultLock,
  vaultReset,
  vaultUnlock,
  type SecretsStatus,
} from '../api/secrets';
import { FormDialog } from './FormDialog';

const describe = {
  none: 'not created',
  locked: 'locked',
  unlocked: 'unlocked',
};

/** Where passwords are kept, and the vault used without a system keychain. */
export function CredentialStorage() {
  const [status, setStatus] = useState<SecretsStatus | null>(null);
  const [dialog, setDialog] = useState<'create' | 'unlock' | 'reset' | null>(
    null,
  );
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const announce = (message: string) =>
    setNotice(previous => ({ id: previous.id + 1, message }));
  const closeDialog = useCallback(() => setDialog(null), []);

  const refresh = useCallback(() => {
    secretsStatus()
      .then(setStatus)
      .catch((reason: unknown) =>
        setNotice(previous => ({
          id: previous.id + 1,
          message: errorMessage(reason),
        })),
      );
  }, []);
  useEffect(refresh, [refresh]);

  const done = (message: string) => () => {
    announce(message);
    refresh();
  };

  return (
    <section aria-label="Credential storage">
      <h3>Credential storage</h3>
      {status && (
        <>
          <p>
            {status.keyringAvailable
              ? 'Passwords are saved in the system keychain.'
              : 'No system keychain is available. Passwords are saved in an encrypted vault.'}
          </p>
          {(status.vault !== 'none' || !status.keyringAvailable) && (
            <p>Vault: {describe[status.vault]}.</p>
          )}
          {status.vault === 'none' && !status.keyringAvailable && (
            <button type="button" onClick={() => setDialog('create')}>
              Create vault
            </button>
          )}
          {status.vault === 'locked' && (
            <button type="button" onClick={() => setDialog('unlock')}>
              Unlock vault
            </button>
          )}
          {status.vault === 'unlocked' && (
            <button
              type="button"
              onClick={() =>
                void vaultLock()
                  .then(done('Vault locked.'))
                  .catch((reason: unknown) => announce(errorMessage(reason)))
              }
            >
              Lock vault
            </button>
          )}
          {status.vault !== 'none' && (
            <button type="button" onClick={() => setDialog('reset')}>
              Delete vault
            </button>
          )}
        </>
      )}
      {dialog === 'create' && (
        <FormDialog
          title="Create a credential vault"
          description="Choose a password of at least 8 characters. It cannot be recovered."
          fields={[
            { label: 'Vault password', kind: 'password' },
            { label: 'Repeat the password', kind: 'password' },
          ]}
          submitLabel="Create"
          onClose={closeDialog}
          onSubmit={async ([password, repeat]) => {
            if (password !== repeat)
              throw { message: 'The two passwords differ.' };
            await vaultCreate(password);
            done('Vault created and unlocked.')();
          }}
        />
      )}
      {dialog === 'unlock' && (
        <FormDialog
          title="Unlock the credential vault"
          fields={[{ label: 'Vault password', kind: 'password' }]}
          submitLabel="Unlock"
          onClose={closeDialog}
          onSubmit={async ([password]) => {
            await vaultUnlock(password);
            done('Vault unlocked.')();
          }}
        />
      )}
      {dialog === 'reset' && (
        <FormDialog
          title="Delete the credential vault"
          description="Every password saved in the vault is deleted. You will have to enter them again."
          submitLabel="Delete"
          onClose={closeDialog}
          onSubmit={async () => {
            await vaultReset();
            done('Vault deleted.')();
          }}
        />
      )}
      <Announcer {...notice} className="settings__status" />
    </section>
  );
}

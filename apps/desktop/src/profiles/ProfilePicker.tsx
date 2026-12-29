import { useState } from 'react';
import { Announcer } from '../Announcer';
import { authRecover } from '../api/auth';
import {
  profileCreate,
  profileSelect,
  type Profile,
  type Profiles,
} from '../api/profiles';
import { errorMessage } from '../api/secrets';
import { TextField } from '../input/TextField';
import { NavScreen } from '../nav/NavScreen';
import { FormDialog } from '../settings/FormDialog';
import { NEW_PIN, sameTwice } from '../settings/pinFields';
import { RecoveryCode } from '../settings/RecoveryCode';

type Dialog =
  | { type: 'pin' | 'recover'; profile: Profile }
  | { type: 'code'; code: string; id: number; pin: string }
  | null;

/**
 * "Who's watching?" (ADR-017). With no profile yet, it creates the first one,
 * which is the admin.
 */
export function ProfilePicker({
  data,
  onSelected,
  onBack,
}: {
  data: Profiles;
  onSelected: () => void;
  /** Returns to the library without switching; absent at launch. */
  onBack?: () => void;
}) {
  const [name, setName] = useState('');
  const [pin, setPin] = useState('');
  const [repeat, setRepeat] = useState('');
  const [dialog, setDialog] = useState<Dialog>(null);
  const [error, setError] = useState({ attempt: 0, message: '' });
  const profiles = data.profiles.filter(profile => !profile.isDisabled);
  // Stays on the creation form while its recovery code is shown.
  const first =
    data.profiles.length === 0 || (dialog?.type === 'code' && name !== '');
  const focused = data.activeId ?? data.lastActiveId ?? profiles[0]?.id;

  const fail = (reason: unknown) =>
    setError(previous => ({
      attempt: previous.attempt + 1,
      message: errorMessage(reason),
    }));
  // Leaving a kids profile asks for its parental PIN.
  const leaving = (id: number) => data.exitFrom != null && id !== data.exitFrom;
  const select = (
    id: number,
    entry: string | null = null,
    exit: string | null = null,
  ) =>
    (exit === null
      ? profileSelect(id, entry)
      : profileSelect(id, entry, exit)
    ).then(onSelected);
  const open = (profile: Profile) => {
    if ((profile.hasPin || leaving(profile.id)) && profile.id !== data.activeId)
      setDialog({ type: 'pin', profile });
    else void select(profile.id).catch(fail);
  };
  const create = () => {
    if (pin !== repeat) return fail('The two PINs differ.');
    void profileCreate(name, 'admin', pin)
      .then(({ profile, recoveryCode }) =>
        setDialog({
          type: 'code',
          code: recoveryCode ?? '',
          id: profile.id,
          pin,
        }),
      )
      .catch(fail);
  };
  /** Closes `shown` without closing a dialog that already replaced it. */
  const close = (shown: Dialog) => () =>
    setDialog(current => (current === shown ? null : current));

  return (
    <main className="profiles" role="application" aria-label="Media centre">
      <NavScreen name="profiles" onBack={onBack}>
        {first ? (
          <>
            <h1>Create the first profile</h1>
            <p>
              It is the admin: it adds sources and manages the other profiles.
            </p>
            <TextField
              label="Profile name"
              value={name}
              onChange={setName}
              defaultFocus
            />
            <TextField
              label="Admin PIN (4 digits)"
              kind="pin"
              value={pin}
              onChange={setPin}
            />
            <TextField
              label="Repeat the PIN"
              kind="pin"
              value={repeat}
              onChange={setRepeat}
              attempt={error.attempt}
              error={error.message}
            />
            <button type="button" onClick={create}>
              Create profile
            </button>
          </>
        ) : (
          <>
            <h1>Who's watching?</h1>
            <div className="profiles__row">
              {profiles.map(profile => (
                <button
                  key={profile.id}
                  type="button"
                  className="profiles__tile"
                  data-nav-id={'profile-' + profile.id}
                  data-nav-default={profile.id === focused ? '' : undefined}
                  onClick={() => open(profile)}
                >
                  <span aria-hidden="true" className="profiles__avatar">
                    {Array.from(profile.name)[0].toUpperCase()}
                  </span>
                  <span>{profile.name}</span>
                  {profile.id === data.activeId ? (
                    <small>in use</small>
                  ) : (
                    profile.hasPin && <small>PIN</small>
                  )}
                </button>
              ))}
            </div>
            {error.message && (
              <Announcer
                id={error.attempt}
                role="alert"
                className="a11y__error"
                message={error.message}
              />
            )}
          </>
        )}
        {dialog?.type === 'pin' && (
          <FormDialog
            key="pin"
            title={
              leaving(dialog.profile.id)
                ? `Open ${dialog.profile.name}`
                : `Enter ${dialog.profile.name}'s PIN`
            }
            fields={[
              ...(leaving(dialog.profile.id)
                ? [{ label: 'Parental PIN', kind: 'pin' as const }]
                : []),
              ...(dialog.profile.hasPin
                ? [{ label: 'PIN', kind: 'pin' as const }]
                : []),
            ]}
            submitLabel="Open"
            onClose={close(dialog)}
            onSubmit={values => {
              const exit = leaving(dialog.profile.id) ? values.shift()! : null;
              return select(dialog.profile.id, values[0] ?? null, exit);
            }}
            extra={
              dialog.profile.role === 'admin'
                ? {
                    label: 'Forgot the PIN?',
                    onClick: () =>
                      setDialog({ type: 'recover', profile: dialog.profile }),
                  }
                : undefined
            }
          />
        )}
        {dialog?.type === 'recover' && (
          <FormDialog
            key="recover"
            title={`New PIN for ${dialog.profile.name}`}
            fields={[{ label: 'Recovery code' }, ...NEW_PIN]}
            submitLabel="Set PIN"
            onClose={close(dialog)}
            onSubmit={async ([code, next, again]) => {
              const entry = sameTwice(next, again);
              const fresh = await authRecover(dialog.profile.id, code, entry);
              setDialog({
                type: 'code',
                code: fresh,
                id: dialog.profile.id,
                pin: entry,
              });
            }}
          />
        )}
        {dialog?.type === 'code' && (
          <RecoveryCode
            key="code"
            code={dialog.code}
            onClose={() => {
              const target = profiles.find(p => p.id === dialog.id);
              // Still in kids mode: the parental PIN is asked with the new PIN.
              if (target && leaving(target.id)) {
                setDialog({ type: 'pin', profile: target });
                return;
              }
              setDialog(null);
              void select(dialog.id, dialog.pin).catch(fail);
            }}
          />
        )}
      </NavScreen>
    </main>
  );
}

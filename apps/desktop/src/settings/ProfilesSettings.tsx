import { useCallback, useEffect, useState } from 'react';
import { Announcer } from '../Announcer';
import { authSetPin } from '../api/auth';
import {
  profileCreate,
  profileDelete,
  profileList,
  profileUpdate,
  type Profile,
  type Profiles,
} from '../api/profiles';
import { errorMessage } from '../api/secrets';
import { FormDialog } from './FormDialog';
import { KidsRules } from './KidsRules';
import { ageLabel } from '../api/parental';
import { NEW_PIN, sameTwice } from './pinFields';

type Dialog =
  | { type: 'add' }
  | { type: 'rename' | 'delete' | 'pin' | 'kids'; profile: Profile }
  | null;

/** Accounts of this installation: names, roles, disabling and deletion. */
export function ProfilesSettings() {
  const [data, setData] = useState<Profiles | null>(null);
  const [dialog, setDialog] = useState<Dialog>(null);
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const announce = useCallback(
    (message: string) =>
      setNotice(previous => ({ id: previous.id + 1, message })),
    [],
  );
  const refresh = useCallback(() => {
    profileList()
      .then(setData)
      .catch((reason: unknown) => announce(errorMessage(reason)));
  }, [announce]);
  useEffect(refresh, [refresh]);

  const done = (message: string) => () => {
    announce(message);
    refresh();
  };
  const update = (
    profile: Profile,
    change: Partial<Profile>,
    message: string,
  ) => {
    const next = { ...profile, ...change };
    return profileUpdate(next.id, next.name, next.role, next.isDisabled)
      .then(done(message))
      .catch((reason: unknown) => announce(errorMessage(reason)));
  };
  const close = () => setDialog(null);

  return (
    <section aria-label="Profiles settings">
      <h3>Profiles</h3>
      <ul className="settings__sources">
        {data?.profiles.map(profile => (
          <li key={profile.id}>
            <strong>{profile.name}</strong>{' '}
            {profile.role === 'admin' ? 'Admin' : 'Viewer'}
            {profile.parental &&
              `, kids: up to ${ageLabel(profile.parental.maxAgeRating)}`}
            {profile.isDisabled && ', disabled'}
            {profile.id === data.activeId && ', in use'}
            <button
              type="button"
              aria-label={`Rename ${profile.name}`}
              onClick={() => setDialog({ type: 'rename', profile })}
            >
              Rename
            </button>
            <button
              type="button"
              aria-label={`Make ${profile.name} ${profile.role === 'admin' ? 'a viewer' : 'an admin'}`}
              onClick={() =>
                void update(
                  profile,
                  { role: profile.role === 'admin' ? 'viewer' : 'admin' },
                  `Role of ${profile.name} changed.`,
                )
              }
            >
              {profile.role === 'admin' ? 'Make viewer' : 'Make admin'}
            </button>
            <button
              type="button"
              aria-label={`${profile.isDisabled ? 'Enable' : 'Disable'} ${profile.name}`}
              onClick={() =>
                void update(
                  profile,
                  { isDisabled: !profile.isDisabled },
                  `${profile.name} ${profile.isDisabled ? 'enabled' : 'disabled'}.`,
                )
              }
            >
              {profile.isDisabled ? 'Enable' : 'Disable'}
            </button>
            {profile.role === 'viewer' && (
              <button
                type="button"
                aria-label={`Kids rules of ${profile.name}`}
                onClick={() => setDialog({ type: 'kids', profile })}
              >
                Kids rules
              </button>
            )}
            {/* Your own PIN is above: it asks for the current one. */}
            {profile.id !== data.activeId && (
              <button
                type="button"
                aria-label={`Set the PIN of ${profile.name}`}
                onClick={() => setDialog({ type: 'pin', profile })}
              >
                Set PIN
              </button>
            )}
            <button
              type="button"
              aria-label={`Delete ${profile.name}`}
              onClick={() => setDialog({ type: 'delete', profile })}
            >
              Delete
            </button>
          </li>
        ))}
      </ul>
      <button type="button" onClick={() => setDialog({ type: 'add' })}>
        Add profile
      </button>
      {dialog?.type === 'add' && (
        <FormDialog
          title="Add a profile"
          fields={[{ label: 'Profile name' }]}
          submitLabel="Add"
          onClose={close}
          onSubmit={async ([name]) => {
            await profileCreate(name, 'viewer');
            done('Profile added.')();
          }}
        />
      )}
      {dialog?.type === 'rename' && (
        <FormDialog
          title={`Rename ${dialog.profile.name}`}
          fields={[{ label: 'New name' }]}
          submitLabel="Rename"
          onClose={close}
          onSubmit={async ([name]) => {
            const { id, role, isDisabled } = dialog.profile;
            await profileUpdate(id, name, role, isDisabled);
            done('Profile renamed.')();
          }}
        />
      )}
      {dialog?.type === 'pin' && (
        <FormDialog
          title={`New PIN for ${dialog.profile.name}`}
          fields={NEW_PIN}
          submitLabel="Save"
          onClose={close}
          onSubmit={async ([pin, repeat]) => {
            await authSetPin(dialog.profile.id, sameTwice(pin, repeat));
            done(`PIN of ${dialog.profile.name} saved.`)();
          }}
        />
      )}
      {dialog?.type === 'kids' && (
        <KidsRules
          profile={dialog.profile}
          onClose={close}
          onDone={message => done(message)()}
          onFail={reason => announce(errorMessage(reason))}
        />
      )}
      {dialog?.type === 'delete' && (
        <FormDialog
          title={`Delete ${dialog.profile.name}?`}
          description="Its progress and history are deleted too."
          submitLabel="Delete"
          onClose={close}
          onSubmit={async () => {
            await profileDelete(dialog.profile.id);
            done('Profile deleted.')();
          }}
        />
      )}
      <Announcer {...notice} className="settings__status" />
    </section>
  );
}

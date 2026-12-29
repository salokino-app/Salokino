import { useState } from 'react';
import { Announcer } from '../Announcer';
import { errorMessage } from '../api/secrets';
import { profileCreate, profileSelect, type Profiles } from '../api/profiles';
import { TextField } from '../input/TextField';
import { NavScreen } from '../nav/NavScreen';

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
  const [error, setError] = useState({ attempt: 0, message: '' });
  const profiles = data.profiles.filter(profile => !profile.isDisabled);
  const first = data.profiles.length === 0;
  const focused = data.activeId ?? data.lastActiveId ?? profiles[0]?.id;

  const fail = (reason: unknown) =>
    setError(previous => ({
      attempt: previous.attempt + 1,
      message: errorMessage(reason),
    }));
  const select = (id: number) =>
    void profileSelect(id).then(onSelected).catch(fail);
  const create = () =>
    void profileCreate(name, 'admin')
      .then(profile => select(profile.id))
      .catch(fail);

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
                  onClick={() => select(profile.id)}
                >
                  <span aria-hidden="true" className="profiles__avatar">
                    {Array.from(profile.name)[0].toUpperCase()}
                  </span>
                  <span>{profile.name}</span>
                  {profile.id === data.activeId && <small>in use</small>}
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
      </NavScreen>
    </main>
  );
}

import { useCallback, useEffect, useRef, useState } from 'react';
import App from './App';
import { errorMessage } from './api/secrets';
import { onProfileChanged, profileList, type Profiles } from './api/profiles';
import { forgetFocus } from './nav/focus';
import { ProfilePicker } from './profiles/ProfilePicker';

/**
 * Shows the picker until a profile is selected, then the library of that
 * profile. The library is keyed by profile, so a switch drops everything read
 * for the previous one.
 */
export function Root() {
  const [data, setData] = useState<Profiles | null>(null);
  const [picking, setPicking] = useState(false);
  const [error, setError] = useState('');

  const owner = useRef<number | null>(null);

  const refresh = useCallback(() => {
    profileList()
      .then(next => {
        // Remembered positions belong to the profile that left. Forgotten
        // before the new library mounts and reads them.
        if (next.activeId !== owner.current) forgetFocus();
        owner.current = next.activeId;
        setData(next);
        setError('');
      })
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }, []);
  useEffect(() => {
    const changed = onProfileChanged(refresh);
    refresh();
    return () => {
      void changed.then(stop => stop()).catch(() => {});
    };
  }, [refresh]);

  if (error)
    return (
      <main role="alert">
        Profiles could not be read: {error}{' '}
        <button type="button" onClick={refresh}>
          Retry
        </button>
      </main>
    );
  if (!data) return <main aria-busy="true">Loading profiles…</main>;

  const active = data.profiles.find(profile => profile.id === data.activeId);
  if (!active || picking)
    return (
      <ProfilePicker
        data={data}
        onBack={active ? () => setPicking(false) : undefined}
        onSelected={() => {
          setPicking(false);
          refresh();
        }}
      />
    );
  return (
    <App
      key={active.id}
      profile={active}
      onSwitchProfile={() => setPicking(true)}
    />
  );
}

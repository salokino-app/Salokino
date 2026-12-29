import { useState } from 'react';
import { Announcer } from '../Announcer';
import { setAutoplay } from '../api/watch';
import { useWatch } from '../browse/useWatch';

/** Whether the next episode starts by itself once the current one ends. */
export function AutoplaySetting() {
  const { state, refresh } = useWatch();
  const [error, setError] = useState('');
  if (!state) return null;
  return (
    <>
      <button
        type="button"
        aria-pressed={state.autoplay}
        onClick={() =>
          void setAutoplay(!state.autoplay)
            .then(refresh)
            .catch((reason: unknown) => setError(String(reason)))
        }
      >
        Play the next episode automatically · {state.autoplay ? 'On' : 'Off'}
      </button>
      {error && (
        <Announcer
          id={0}
          role="alert"
          className="settings__error"
          message={error}
        />
      )}
    </>
  );
}

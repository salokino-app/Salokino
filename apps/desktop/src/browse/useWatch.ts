import { useCallback, useEffect, useRef, useState } from 'react';
import {
  onWatchChanged,
  watchState,
  type Progress,
  type WatchState,
} from '../api/watch';

/** Resume point shown to the user: mpv restarts a few seconds before the saved position. */
export const resumeSeconds = (progress: Progress) =>
  Math.max(0, progress.positionMs / 1000 - 5);

/** The saved watch state of the current profile, refreshed on `watch-changed`. */
export function useWatch() {
  const [state, setState] = useState<WatchState | null>(null);
  const [error, setError] = useState('');
  const request = useRef(0);
  const refresh = useCallback(() => {
    const id = ++request.current;
    watchState()
      .then(next => {
        if (id !== request.current) return;
        setState(next);
        setError('');
      })
      .catch((reason: unknown) => {
        if (id === request.current) setError(String(reason));
      });
  }, []);
  useEffect(() => {
    const changed = onWatchChanged(refresh);
    refresh();
    return () => {
      ++request.current;
      void changed.then(stop => stop()).catch(() => {});
    };
  }, [refresh]);
  return { state, error, refresh };
}

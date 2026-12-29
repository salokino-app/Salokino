import { useCallback, useEffect, useRef, useState } from 'react';
import {
  librarySetDefaultTheme,
  librarySetTheme,
  libraryTheme,
  type ThemeView,
} from '../api/theme';
import { onWatchChanged } from '../api/watch';
import { applyTheme } from './apply';

/**
 * The theme of the active profile. A profile switch remounts the library (see
 * Root), which reads it again.
 */
export function useTheme() {
  const [view, setView] = useState<ThemeView | null>(null);
  const [error, setError] = useState('');
  const request = useRef(0);

  const show = useCallback((load: Promise<ThemeView>) => {
    const id = ++request.current;
    return load.then(
      next => {
        if (id !== request.current) return;
        if (next.theme) applyTheme(next.theme);
        setView(next);
        setError('');
      },
      (reason: unknown) => {
        if (id === request.current) setError(String(reason));
      },
    );
  }, []);

  useEffect(() => {
    const changed = onWatchChanged(() => void show(libraryTheme()));
    void show(libraryTheme());
    return () => {
      void changed.then(stop => stop()).catch(() => {});
    };
  }, [show]);

  const choose = useCallback(
    (theme: string | null) => show(librarySetTheme(theme)),
    [show],
  );

  const chooseDefault = useCallback(
    (theme: string) => show(librarySetDefaultTheme(theme)),
    [show],
  );

  return {
    chooseDefault,
    view,
    warning: error
      ? 'The theme could not be loaded: ' + error
      : (view?.warning ?? ''),
    choose,
  };
}

export type Appearance = ReturnType<typeof useTheme>;

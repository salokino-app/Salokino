import { useCallback, useEffect, useRef, useState } from 'react';
import {
  libraryAccessibility,
  librarySetAccessibility,
  type Accessibility,
} from '../api/accessibility';
import { onWatchChanged } from '../api/watch';

function apply({ textScale, reduceMotion }: Accessibility) {
  const root = document.documentElement;
  root.style.setProperty('--text-scale', String(textScale / 100));
  // The system setting is honoured in CSS whatever this says.
  root.toggleAttribute('data-reduce-motion', reduceMotion);
}

/** The text and motion preferences of the active profile. */
export function useAccessibility() {
  const [value, setValue] = useState<Accessibility | null>(null);
  const [error, setError] = useState('');
  const request = useRef(0);

  const show = useCallback((load: Promise<Accessibility>) => {
    const id = ++request.current;
    return load.then(
      next => {
        if (id !== request.current || !next) return;
        apply(next);
        setValue(next);
        setError('');
      },
      (reason: unknown) => {
        if (id === request.current) setError(String(reason));
      },
    );
  }, []);

  useEffect(() => {
    // Also emitted by Rust when the profile changes.
    const changed = onWatchChanged(() => void show(libraryAccessibility()));
    void show(libraryAccessibility());
    return () => {
      void changed.then(stop => stop()).catch(() => {});
    };
  }, [show]);

  const save = useCallback(
    (next: Accessibility) => show(librarySetAccessibility(next)),
    [show],
  );

  return { value, error, save };
}

export type AccessibilityPreferences = ReturnType<typeof useAccessibility>;

import { useEffect, useState } from 'react';
import {
  librarySourceStates,
  onSourceState,
  type SourceHealth,
} from '../api/health';

/** The last known state of each source, by id. */
export function useSourceStates() {
  const [states, setStates] = useState(new Map<number, SourceHealth>());
  useEffect(() => {
    let active = true;
    const merge = (list: SourceHealth[]) => {
      if (active)
        setStates(
          previous =>
            new Map([...previous, ...list.map(h => [h.id, h] as const)]),
        );
    };
    const listener = onSourceState(health => merge([health]));
    // Without events (tests, a closing window) the snapshot is still read.
    void listener
      .catch(() => {})
      .then(() => librarySourceStates())
      .then(list => merge(list ?? []))
      .catch(() => {});
    return () => {
      active = false;
      void listener.then(stop => stop()).catch(() => {});
    };
  }, []);
  return states;
}

import { useEffect, useState } from 'react';
import { onPlayerState, playerSnapshot, type PlayerState } from '../api/player';

/** Pause flag and position of the item playing now, in seconds. */
export function usePlayback() {
  const [state, setState] = useState({
    paused: false,
    position: 0,
    duration: 0,
  });
  useEffect(() => {
    let active = true;
    const apply = (event: PlayerState) => {
      if (!active) return;
      if (event.name === 'pause')
        setState(s => ({ ...s, paused: event.value }));
      else if (event.name === 'time-pos')
        setState(s => ({ ...s, position: event.value }));
      else if (event.name === 'duration')
        setState(s => ({ ...s, duration: event.value }));
      else if (event.name === 'started')
        setState(s => ({ ...s, position: 0, duration: 0 }));
    };
    const listener = onPlayerState(apply);
    void listener
      .then(async () => (await playerSnapshot()).forEach(apply))
      .catch(() => {});
    return () => {
      active = false;
      void listener.then(stop => stop()).catch(() => {});
    };
  }, []);
  return state;
}

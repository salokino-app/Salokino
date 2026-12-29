/**
 * Follows the TV: events are buffered until the snapshot is read, then only
 * newer revisions apply. A closed socket starts again with a fresh snapshot.
 */
import { AppState } from 'react-native';
import type { Endpoint } from '../pairing/tls';
import { openEvents, tls } from '../pairing/tls';
import type { Pairing } from '../secureStorage';
import { apply, type TvEvent, type TvState } from './state';

/** Events kept while the snapshot is read. */
const BUFFER = 100;
/** Waits before each new attempt; after the last, the TV is searched again. */
export const RETRY_MS = [1000, 2000, 5000];

export interface Listener {
  onState: (state: TvState) => void;
  /** The profile changed: nothing shown so far may stay. */
  onReset: () => void;
  /** The socket closed and is being opened again. */
  onReconnecting: () => void;
  /** Revoked, or not reachable at this address any more. */
  onLost: () => void;
}

export function follow(
  tv: Endpoint,
  pairing: Pairing,
  listener: Listener,
): () => void {
  let stopped = false;
  let failures = 0;
  let close: (() => void) | undefined;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let state: TvState | null = null;
  let buffer: TvEvent[] = [];
  // Answers of an earlier socket or snapshot request are ignored.
  let generation = 0;

  // Android may drop the socket in the background: start over on return.
  let away = false;
  const appState = AppState.addEventListener('change', next => {
    if (next === 'background') away = true;
    else if (next === 'active' && away) {
      away = false;
      failures = 0;
      clearTimeout(timer);
      close?.();
      open();
    }
  });

  const stop = () => {
    appState.remove();
    stopped = true;
    generation++;
    clearTimeout(timer);
    close?.();
  };

  function lost() {
    if (stopped) return;
    stop();
    listener.onLost();
  }

  function retry() {
    close?.();
    generation++;
    if (stopped) return;
    if (failures >= RETRY_MS.length) return lost();
    listener.onReconnecting();
    timer = setTimeout(open, RETRY_MS[failures++]);
  }

  async function snapshot() {
    const attempt = ++generation;
    state = null;
    try {
      const response = await tls.request(
        tv,
        pairing.certificateFingerprint,
        'GET',
        '/api/v1/state',
        pairing.deviceToken,
        null,
      );
      if (attempt !== generation) return;
      if (response.status === 401) return lost();
      if (response.status !== 200) return retry();
      state = buffer.reduce(apply, JSON.parse(response.body) as TvState);
      buffer = [];
      failures = 0;
      listener.onState(state);
    } catch {
      if (attempt === generation) retry();
    }
  }

  function receive(event: TvEvent) {
    if (event.event === 'profile.changed') {
      // The other profile's view is dropped, then read again.
      buffer = [];
      listener.onReset();
      void snapshot();
    } else if (state) {
      state = apply(state, event);
      listener.onState(state);
    } else if (buffer.push(event) > BUFFER) {
      retry();
    }
  }

  function open() {
    if (stopped) return;
    generation++;
    state = null;
    buffer = [];
    let closed = false;
    const shut = openEvents(
      tv,
      pairing.certificateFingerprint,
      pairing.deviceToken,
      event => {
        if (stopped || closed) return;
        if (event.type === 'open') void snapshot();
        else if (event.type === 'message') {
          receive(JSON.parse(event.text!) as TvEvent);
        } else if (event.code === 1008 || event.code === 401) lost();
        else retry();
      },
    );
    close = () => {
      closed = true;
      shut();
    };
  }

  open();
  return stop;
}

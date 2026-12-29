import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export type SourceState = 'online' | 'offline' | 'refused' | 'share-not-found';

export interface SourceHealth {
  id: number;
  name: string;
  state: SourceState;
}

/** The sources whose state has been checked. */
export function librarySourceStates(): Promise<SourceHealth[]> {
  return invoke<SourceHealth[]>('library_source_states');
}

/** Tries to reach a source again. */
export function libraryRetrySource(sourceId: number): Promise<SourceState> {
  return invoke<SourceState>('library_retry_source', {
    sourceId,
    region: new Intl.Locale(navigator.language).region ?? 'US',
  });
}

export function onSourceState(
  handler: (health: SourceHealth) => void,
): Promise<UnlistenFn> {
  return listen<SourceHealth>('source-state', event => handler(event.payload));
}

/** What is wrong with a source that is not online, and what to do about it. */
export const STATE_TEXT: Record<Exclude<SourceState, 'online'>, string> = {
  offline:
    'is offline or unreachable. Check that it is switched on and connected, then retry.',
  refused:
    'refused the login. Replace the login under Settings, or unlock the credential store, then retry.',
  'share-not-found':
    'no longer has this share. Restore it on the server, or remove the source under Settings.',
};

export const STATE_LABEL: Record<Exclude<SourceState, 'online'>, string> = {
  offline: 'Source offline',
  refused: 'Login refused',
  'share-not-found': 'Share not found',
};

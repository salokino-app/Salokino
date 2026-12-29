import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface Progress {
  path: string;
  positionMs: number;
  finished: boolean;
  available: boolean;
}

export interface WatchState {
  profileId: number;
  autoplay: boolean;
  progress: Progress[];
  continueWatching: { path: string; available: boolean }[];
}

export const watchState = () => invoke<WatchState>('library_watch_state');
export const setAutoplay = (enabled: boolean) =>
  invoke<void>('library_set_autoplay', { enabled });
export const onWatchChanged = (refresh: () => void) =>
  listen('watch-changed', refresh);

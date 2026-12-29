import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export type MediaKind = 'track' | 'podcast_episode';
export type Repeat = 'off' | 'one' | 'all';

export interface QueueEntry {
  entryId: string;
  mediaKind: MediaKind;
  mediaId: number;
  title: string;
  subtitle: string;
  available: boolean;
}

export interface QueueView {
  current: QueueEntry | null;
  entries: QueueEntry[];
  shuffle: boolean;
  repeat: Repeat;
}

export const queueState = () => invoke<QueueView>('queue_state');
export const queuePlayItems = (
  mediaKind: MediaKind,
  mediaIds: number[],
  start: number,
) => invoke<void>('queue_play_items', { mediaKind, mediaIds, start });
export const queueAdd = (mediaKind: MediaKind, mediaId: number) =>
  invoke<void>('queue_add', { mediaKind, mediaId });
export const queueStart = () => invoke<void>('queue_start');
export const queueNext = () => invoke<void>('queue_next_item');
export const queuePrevious = () => invoke<void>('queue_previous_item');
export const queueMove = (entryId: string, position: number) =>
  invoke<void>('queue_move', { entryId, position });
export const queueRemove = (entryId: string) =>
  invoke<void>('queue_remove', { entryId });
export const queueSetShuffle = (shuffle: boolean) =>
  invoke<void>('queue_set_shuffle', { shuffle });
export const queueSetRepeat = (repeat: Repeat) =>
  invoke<void>('queue_set_repeat', { repeat });

export function onQueueChanged(handler: () => void): Promise<UnlistenFn> {
  return listen('queue-changed', handler);
}

export function onQueueNotice(
  handler: (message: string) => void,
): Promise<UnlistenFn> {
  return listen<string>('queue-notice', event => handler(event.payload));
}

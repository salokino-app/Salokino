import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type { MediaRef } from './lists';

export type DownloadStatus =
  | 'queued'
  | 'downloading'
  | 'complete'
  | 'failed'
  | 'cancelled';

export interface Download {
  id: number;
  mediaKind: MediaRef['mediaKind'];
  mediaId: number;
  title: string;
  /** The original, to play it by. `null` when it may not be shown. */
  path: string | null;
  status: DownloadStatus;
  doneBytes: number;
  totalBytes: number | null;
  error: string | null;
  profile: string;
}

export interface Downloads {
  jobs: Download[];
  /** Of every account. */
  usedBytes: number;
  limitBytes: number;
  folder: string | null;
}

export const downloadAdd = (media: MediaRef) =>
  invoke<number>('download_add', { media });
export const downloadList = () => invoke<Downloads>('download_list');
/** Library paths of the videos with a copy the active profile may play. */
export const downloadOfflineVideos = () =>
  invoke<string[]>('download_offline_videos');
export const downloadAdminList = () => invoke<Downloads>('download_admin_list');
export const downloadSetSettings = (
  folder: string | null,
  limitBytes: number,
) => invoke<void>('download_set_settings', { folder, limitBytes });
export const downloadCancel = (id: number) =>
  invoke<void>('download_cancel', { id });
export const downloadRetry = (id: number) =>
  invoke<void>('download_retry', { id });
export const downloadRemove = (id: number) =>
  invoke<void>('download_remove', { id });
export const onDownloads = (handler: () => void): Promise<UnlistenFn> =>
  listen('downloads-changed', handler);

/** Only files of a share or of a podcast feed have something to copy. */
export const onShare = (path: string) => path.startsWith('smb://');

export function formatBytes(bytes: number): string {
  if (bytes >= 1024 ** 3) return `${(bytes / 1024 ** 3).toFixed(1)} GB`;
  return `${Math.ceil(bytes / 1024 ** 2)} MB`;
}

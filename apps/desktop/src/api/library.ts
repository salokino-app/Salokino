import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface Source {
  id: number;
  name: string;
  path: string;
  mediaCount: number;
  lastScannedAt: string | null;
  /** A scan of the source is running right now. */
  scanning: boolean;
  /** A login is saved for this source; it never reaches the interface. */
  hasCredential: boolean;
}

export interface MediaItem {
  id: number;
  sourceId: number;
  /** Absolute path of the file. */
  path: string;
  kind: 'video' | 'audio';
  sizeBytes: number;
  title: string;
  year: number | null;
  summary: string | null;
  ageRating: number | null;
  certification: string | null;
  certificationRegion: string | null;
  posterPath: string | null;
}

export interface ScanReport {
  added: number;
  modified: number;
  removed: number;
  /** Folders that could not be read; nothing was removed when not zero. */
  skipped: number;
  total: number;
}

/** Emitted by Rust while a source is scanned. */
export interface ScanEvent {
  sourceId: number;
  state: 'progress' | 'done' | 'error';
  /** Media files found so far. */
  scanned: number;
  report: ScanReport | null;
  message: string | null;
}

export function librarySources(): Promise<Source[]> {
  return invoke<Source[]>('library_sources');
}

/** Adds a local folder as a source; the scan starts in the background. */
export function libraryAddSource(name: string, path: string): Promise<Source> {
  return invoke<Source>('library_add_source', { name, path, region: region() });
}

export interface SmbShare {
  name: string;
  server: string;
  share: string;
  /** Empty to connect as a guest. */
  username: string;
  password: string;
}

/** Adds an SMB share as a source; the scan starts in the background. */
export function libraryAddSmbSource(share: SmbShare): Promise<Source> {
  return invoke<Source>('library_add_smb_source', {
    ...share,
    region: region(),
  });
}

export interface SmbServer {
  name: string;
  /** What to enter as the server. */
  address: string;
}

/** Searches the local network for SMB servers; best effort. */
export function libraryDiscoverSmb(): Promise<SmbServer[]> {
  return invoke<SmbServer[]>('library_discover_smb');
}

export function libraryRescanSource(sourceId: number): Promise<void> {
  return invoke('library_rescan_source', { sourceId, region: region() });
}

/** Removes the source and its media from the library, never from the disk. */
export function libraryRemoveSource(sourceId: number): Promise<void> {
  return invoke('library_remove_source', { sourceId });
}

export function libraryMedia(kind?: 'video' | 'audio'): Promise<MediaItem[]> {
  return invoke<MediaItem[]>('library_media', { kind: kind ?? null });
}

export function onLibraryScan(
  handler: (event: ScanEvent) => void,
): Promise<UnlistenFn> {
  return listen<ScanEvent>('library-scan', event => handler(event.payload));
}

function region(): string {
  return new Intl.Locale(navigator.language).region ?? 'US';
}

export function onLibraryMetadata(handler: () => void): Promise<UnlistenFn> {
  return listen('library-metadata', handler);
}

export function libraryPoster(path: string): Promise<ArrayBuffer> {
  return invoke('library_poster', { path });
}

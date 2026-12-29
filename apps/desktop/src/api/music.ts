import { invoke } from '@tauri-apps/api/core';

export interface Track {
  id: number;
  path: string;
  title: string;
  artist: string;
  albumId: number;
  album: string;
  albumArtist: string;
  year: number | null;
  disc: number;
  number: number | null;
  durationMs: number | null;
  explicit: boolean;
  coverKey: string | null;
  available: boolean;
}

/** Visible tracks in album order, filtered by the words of `text`. */
export function musicTracks(text = ''): Promise<Track[]> {
  return invoke<Track[]>('music_tracks', { text });
}

export function libraryImage(key: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>('library_image', { key });
}

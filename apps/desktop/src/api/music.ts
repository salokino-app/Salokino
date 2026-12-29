import { invoke } from '@tauri-apps/api/core';

export interface Track {
  id: number;
  path: string;
  title: string;
  artist: string;
  albumId: number;
  album: string;
  albumArtist: string;
  albumArtistId: number;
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

export type Lyrics =
  | { kind: 'synced'; lines: { ms: number; text: string }[] }
  | { kind: 'plain'; lines: string[] };

export function musicLyrics(trackId: number): Promise<Lyrics | null> {
  return invoke<Lyrics | null>('music_lyrics', { trackId });
}

export function libraryImage(key: string): Promise<ArrayBuffer> {
  return invoke<ArrayBuffer>('library_image', { key });
}

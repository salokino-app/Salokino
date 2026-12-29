import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export interface BrowseItem {
  id: number;
  path: string;
  sourceId: number;
  source: string;
  title: string;
  year: number | null;
  genres: string[];
  summary: string | null;
  posterPath: string | null;
  series: string | null;
  seriesId: string | null;
  /** TMDB id of the series, its media id in lists. */
  seriesRef?: number | null;
  seriesSummary: string | null;
  season: number | null;
  episode: number | null;
  /** Where the shown information comes from. */
  provenance?: string | null;
}

export interface BrowseQuery {
  text?: string;
  sort?: 'recent' | 'title' | 'year';
  genre?: string;
  year?: number;
  sourceId?: number;
}

export function libraryBrowse(query: BrowseQuery) {
  return invoke<BrowseItem[]>('library_browse', { query });
}

// #28 publishes this event after committing recognition results.
export function onRecognition(refresh: () => void) {
  return listen('library-metadata', refresh);
}

export function cachedPoster(path: string, tile?: boolean) {
  return invoke<ArrayBuffer>('library_poster', { path, tile });
}

import { invoke } from '@tauri-apps/api/core';

export interface Correction {
  fileName: string;
  title: string | null;
  year: number | null;
  summary: string | null;
  ageRating: number | null;
  certification: string | null;
  certificationRegion: string | null;
  provenance: string | null;
  /** Fields typed by an admin. */
  edited: string[];
  corrected: boolean;
  searchTitle: string;
  season: number | null;
  episode: number | null;
  canSearch: boolean;
}

export type Catalogue = 'movie' | 'tv';

export interface Candidate {
  tmdbId: number;
  title: string;
  year: number | null;
  overview: string | null;
}

export interface Edit {
  title: string;
  year: number | null;
  summary: string | null;
  ageRating: number | null;
}

const region = () => new Intl.Locale(navigator.language).region ?? 'US';

export const correctionGet = (fileId: number) =>
  invoke<Correction>('correction_get', { fileId });
export const correctionSearch = (catalogue: Catalogue, query: string) =>
  invoke<Candidate[]>('correction_search', {
    catalogue,
    query,
    year: null,
  });
export const correctionChoose = (
  fileId: number,
  tmdbId: number,
  episode: { season: number; episode: number } | null,
) =>
  invoke<void>('correction_choose', {
    fileId,
    tmdbId,
    season: episode?.season ?? null,
    episode: episode?.episode ?? null,
    region: region(),
  });
export const correctionSave = (fileId: number, edit: Edit) =>
  invoke<void>('correction_save', { fileId, edit });
export const correctionReset = (fileId: number) =>
  invoke<void>('correction_reset', { fileId, region: region() });

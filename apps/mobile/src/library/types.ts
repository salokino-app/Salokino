/** Answers of the library routes (api-reference.md). */
import type { MediaKind } from '../remote/state';

export interface TitleRef {
  media_kind: MediaKind;
  media_id: string;
}

export interface Title extends TitleRef {
  title: string;
  subtitle?: string;
  available: boolean;
}

export interface Page {
  active_profile_id: string;
  items: Title[];
  next_offset?: number | null;
}

export interface Detail extends Title {
  year: number | null;
  summary: string | null;
  saved_progress: {
    status: 'in_progress' | 'finished';
    position_ms: number;
  } | null;
  favourite: boolean;
  watchlisted: boolean;
}

/** Films and the like; series, albums and artists cannot be opened yet. */
export const isPlayable = (kind: string) =>
  ['film', 'episode', 'track', 'podcast_episode'].includes(kind);

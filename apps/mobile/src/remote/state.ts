/** The TV state as `GET /state` and the events give it (api-reference.md). */

export interface Track {
  id: string;
  label: string;
}

export interface Tracks {
  status: 'idle' | 'loading' | 'ready';
  audio_tracks: Track[];
  subtitle_tracks: Track[];
  audio_track_id: string | null;
  subtitle_track_id: string | null;
}

export type MediaKind = 'film' | 'episode' | 'track' | 'podcast_episode';

export interface QueueEntry {
  entry_id: string;
  media_kind: MediaKind;
  media_id: string;
}

export interface Source {
  source_id: string;
  status: string;
}

export interface TvState {
  revision: number;
  active_profile_id: string | null;
  playback: { state: 'idle' | 'playing' | 'paused'; volume: number };
  progress: { position_ms: number; duration_ms: number | null };
  media: { title: string } | null;
  tracks: Tracks;
  entries: QueueEntry[];
  sources: Source[];
  /** Revision of the last change of titles or sources; set by the phone. */
  changes?: number;
}

export interface TvEvent {
  event: string;
  revision: number;
  data: unknown;
}

/** Applies an event newer than the state; older or unknown ones change nothing. */
export function apply(
  state: TvState,
  { event, revision, data }: TvEvent,
): TvState {
  if (revision <= state.revision) return state;
  const next = { ...state, revision };
  switch (event) {
    case 'media.changed':
      next.media = (data as { media: TvState['media'] }).media;
      break;
    case 'playback.tracks':
      next.tracks = data as Tracks;
      break;
    case 'playback.state':
      next.playback = data as TvState['playback'];
      break;
    case 'playback.progress':
      next.progress = data as TvState['progress'];
      break;
    case 'queue.changed':
      next.entries = (data as { entries: QueueEntry[] }).entries;
      break;
    case 'library.changed':
      next.changes = revision;
      break;
    case 'source.status': {
      const source = data as Source;
      next.sources = [
        ...next.sources.filter(s => s.source_id !== source.source_id),
        source,
      ];
      next.changes = revision;
      break;
    }
  }
  return next;
}

const two = (n: number) => String(n).padStart(2, '0');

/** `1:02:03` or `4:05`. */
export function time(ms: number): string {
  const seconds = Math.floor(ms / 1000);
  const hours = Math.floor(seconds / 3600);
  const minutes = Math.floor(seconds / 60) % 60;
  return hours > 0
    ? `${hours}:${two(minutes)}:${two(seconds % 60)}`
    : `${minutes}:${two(seconds % 60)}`;
}

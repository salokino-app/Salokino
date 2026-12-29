import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';

export interface UpNext {
  session: number;
  path: string;
  seconds: number;
}

/** One audio or subtitle track; ids are strings (`aud_1`, `sub_2`). */
export type Track = { id: string; label: string };

/** Same shape as the remote API's `GET /playback/tracks`. */
export type Tracks = {
  status: 'idle' | 'loading' | 'ready';
  audio_tracks: Track[];
  subtitle_tracks: Track[];
  audio_track_id: string | null;
  subtitle_track_id: string | null;
};

export type PlayerState =
  | { name: 'playing-item' | 'returned'; value: string }
  | { name: 'profile'; value: number }
  | { name: 'up-next'; value: UpNext | null }
  | { name: 'pause'; value: boolean }
  | { name: 'time-pos'; value: number }
  | { name: 'duration'; value: number }
  | { name: 'filename'; value: string }
  | { name: 'idle'; value: boolean }
  | { name: 'tracks'; value: Tracks }
  /** mpv started a new file; earlier errors belong to the previous one. */
  | { name: 'started' }
  | { name: 'error'; value: string };

/** Opens a file listed by `playerVideos` and plays it from the start. */
export function playerLoad(path: string, fromStart = false): Promise<void> {
  return invoke('player_load', { path, fromStart });
}

export const chooseNext = (session: number, play: boolean) =>
  invoke<void>('player_choose_next', { session, play });

/** Pauses or resumes playback. */
export function playerTogglePause(): Promise<void> {
  return invoke('player_toggle_pause');
}

/** Moves the position by `seconds`, backwards when negative. */
export function playerSeek(seconds: number): Promise<void> {
  return invoke('player_seek', { seconds });
}

/** Switches the audio track without restarting playback. */
export function playerSetAudioTrack(trackId: string): Promise<void> {
  return invoke('player_set_audio_track', { trackId });
}

/** Switches the subtitles without restarting playback; `null` turns them off. */
export function playerSetSubtitleTrack(trackId: string | null): Promise<void> {
  return invoke('player_set_subtitle_track', { trackId });
}

/** Stops playback and unloads the file. */
export function playerStop(): Promise<void> {
  return invoke('player_stop');
}

/** Returns the current playback state, to fill in events missed before listening. */
export function playerSnapshot(): Promise<PlayerState[]> {
  return invoke<PlayerState[]>('player_snapshot');
}

/** The videos the player can open, and the folders they are read from. */
export type VideoLibrary = { dirs: string[]; files: string[] };

/** Lists the videos in the folder next to the app and in the user's videos folder. */
export function playerVideos(): Promise<VideoLibrary> {
  return invoke<VideoLibrary>('player_videos');
}

/** Subscribes to playback property changes emitted by Rust. */
export function onPlayerState(
  handler: (state: PlayerState) => void,
): Promise<UnlistenFn> {
  return listen<PlayerState>('player-state', event => handler(event.payload));
}

export type SubtitleSettings = {
  size: 'small' | 'medium' | 'large' | 'extra-large';
  color: 'white' | 'yellow' | 'cyan' | 'green';
  background: 'none' | 'shaded' | 'black';
  /** Offset of the current file only; positive shows subtitles later. */
  delay_ms: number;
};

export type SubtitleStyle = Omit<SubtitleSettings, 'delay_ms'>;

export const playerSubtitleSettings = () =>
  invoke<SubtitleSettings>('player_subtitle_settings');
export const playerSetSubtitleStyle = (style: SubtitleStyle) =>
  invoke<SubtitleSettings>('player_set_subtitle_style', { style });
export const playerSetSubtitleDelay = (delayMs: number) =>
  invoke<SubtitleSettings>('player_set_subtitle_delay', { delayMs });

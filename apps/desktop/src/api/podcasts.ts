import { invoke } from '@tauri-apps/api/core';

export interface Podcast {
  id: number;
  title: string;
  author: string | null;
  overview: string | null;
  explicit: boolean;
  coverKey: string | null;
  lastError: string | null;
}

export interface Episode {
  id: number;
  title: string;
  publishedAt: string | null;
  durationMs: number | null;
  explicit: boolean;
  available: boolean;
}

export const podcastList = () => invoke<Podcast[]>('podcast_list');
export const podcastEpisodes = (podcastId: number) =>
  invoke<Episode[]>('podcast_episodes', { podcastId });
export const podcastSubscribe = (url: string) =>
  invoke<number>('podcast_subscribe', { url });
export const podcastRefresh = (podcastId: number) =>
  invoke<void>('podcast_refresh', { podcastId });
export const podcastUnsubscribe = (podcastId: number) =>
  invoke<void>('podcast_unsubscribe', { podcastId });

import { invoke } from '@tauri-apps/api/core';
import type { BrowseItem } from './browse';

export interface MediaRef {
  mediaKind:
    | 'film'
    | 'series'
    | 'episode'
    | 'artist'
    | 'album'
    | 'track'
    | 'podcast'
    | 'podcast_episode';
  mediaId: number;
}

export interface ListItem extends MediaRef {
  /** A restricted item has neither title nor path. */
  status: 'available' | 'unavailable' | 'missing' | 'restricted';
  title: string | null;
  path: string | null;
}

export interface Playlist {
  id: number;
  name: string;
  entries: number;
}

export type PlaylistEntry = ListItem & { entryId: number };

/** The film or episode itself. */
export const fileRef = (item: BrowseItem): MediaRef => ({
  mediaKind: item.seriesId ? 'episode' : 'film',
  mediaId: item.id,
});

/** The film, or the whole series an episode belongs to. */
export const titleRef = (item: BrowseItem): MediaRef =>
  item.seriesRef
    ? { mediaKind: 'series', mediaId: item.seriesRef }
    : fileRef(item);

export const sameMedia = (a: MediaRef, b: MediaRef) =>
  a.mediaKind === b.mediaKind && a.mediaId === b.mediaId;

/** Music and podcasts, which play through the queue. */
export const isAudio = ({ mediaKind }: MediaRef) =>
  !['film', 'series', 'episode'].includes(mediaKind);

export const favouritesList = () => invoke<ListItem[]>('favourites_list');
export const favouriteSet = (media: MediaRef, favourite: boolean) =>
  invoke<void>('favourite_set', { media, favourite });
export const watchlistList = () => invoke<ListItem[]>('watchlist_list');
export const watchlistSet = (media: MediaRef, listed: boolean) =>
  invoke<void>('watchlist_set', { media, listed });
export const playlistsList = () => invoke<Playlist[]>('playlists_list');
export const playlistCreate = (name: string) =>
  invoke<number>('playlist_create', { name });
export const playlistRename = (playlistId: number, name: string) =>
  invoke<void>('playlist_rename', { playlistId, name });
export const playlistDelete = (playlistId: number) =>
  invoke<void>('playlist_delete', { playlistId });
export const playlistEntries = (playlistId: number) =>
  invoke<PlaylistEntry[]>('playlist_entries', { playlistId });
export const playlistAdd = (playlistId: number, media: MediaRef) =>
  invoke<void>('playlist_add', { playlistId, media });
export const playlistRemoveEntry = (playlistId: number, entryId: number) =>
  invoke<void>('playlist_remove_entry', { playlistId, entryId });
export const playlistMoveEntry = (
  playlistId: number,
  entryId: number,
  position: number,
) => invoke<void>('playlist_move_entry', { playlistId, entryId, position });

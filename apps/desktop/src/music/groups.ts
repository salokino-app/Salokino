import type { Track } from '../api/music';

export interface Album {
  id: number;
  title: string;
  artist: string;
  artistId: number;
  year: number | null;
  coverKey: string | null;
  explicit: boolean;
  tracks: Track[];
}

/** Albums in the order of the track list, which Rust sorts by album artist. */
export function albums(tracks: Track[]): Album[] {
  const found = new Map<number, Album>();
  for (const track of tracks) {
    let album = found.get(track.albumId);
    if (!album) {
      album = {
        id: track.albumId,
        title: track.album,
        artist: track.albumArtist,
        artistId: track.albumArtistId,
        year: track.year,
        coverKey: track.coverKey,
        explicit: false,
        tracks: [],
      };
      found.set(track.albumId, album);
    }
    album.coverKey ??= track.coverKey;
    album.explicit ||= track.explicit;
    album.tracks.push(track);
  }
  return [...found.values()];
}

export function artists(tracks: Track[]) {
  const found = new Map<string, Album[]>();
  for (const album of albums(tracks))
    found.set(album.artist, [...(found.get(album.artist) ?? []), album]);
  return [...found].map(([name, list]) => ({
    name,
    id: list[0].artistId,
    albums: list,
  }));
}

import { useState } from 'react';
import { Announcer } from '../Announcer';
import { TextField } from '../input/TextField';
import { FavouriteButton } from '../lists/FavouriteButton';
import { useFavourites } from '../lists/useFavourites';
import { BACK_KEYS } from '../nav/spatial';
import { AlbumGrid } from './AlbumGrid';
import { albums, artists } from './groups';
import { NowPlaying } from './NowPlaying';
import { TrackList } from './TrackList';
import { useTracks } from './useTracks';
import './music.css';

const views = ['Albums', 'Artists', 'Tracks'] as const;

export function MusicPage({ revision }: { revision: number }) {
  const [view, setView] = useState<(typeof views)[number]>('Albums');
  const [text, setText] = useState('');
  const [artist, setArtist] = useState<string | null>(null);
  const [albumId, setAlbumId] = useState<number | null>(null);
  const result = useTracks(text, revision);
  const tracks = result?.tracks ?? [];
  const allAlbums = albums(tracks);
  const album = allAlbums.find(a => a.id === albumId);
  const artistGroups = artists(tracks);
  const group = artistGroups.find(a => a.name === artist);
  const favourites = useFavourites();
  /** Back leaves the open album or artist before leaving the page. */
  function back() {
    if (albumId !== null) setAlbumId(null);
    else if (artist !== null) setArtist(null);
  }

  const count =
    view === 'Albums'
      ? `${allAlbums.length} albums`
      : view === 'Artists'
        ? `${artistGroups.length} artists`
        : `${tracks.length} tracks`;
  const heading = album?.title ?? group?.name ?? 'Music';

  return (
    <div
      onKeyDown={event => {
        const target = event.target as HTMLElement;
        const erasing = event.key === 'Backspace' && target.matches('input');
        if (
          BACK_KEYS.includes(event.key) &&
          (album || group) &&
          !erasing &&
          !target.closest('dialog') &&
          !event.repeat
        ) {
          event.preventDefault();
          back();
        }
      }}
    >
      <h1>{heading}</h1>
      <NowPlaying />
      {album || group ? (
        <div className="filters">
          <button data-nav-id="music-back" onClick={back}>
            Back
          </button>
          <FavouriteButton
            favourites={favourites}
            media={
              album
                ? { mediaKind: 'album', mediaId: album.id }
                : { mediaKind: 'artist', mediaId: group!.id }
            }
            name={heading}
          />
        </div>
      ) : (
        <>
          <div className="filters" role="group" aria-label="Music view">
            {views.map(name => (
              <button
                key={name}
                data-nav-id={'music-view-' + name}
                aria-pressed={view === name}
                onClick={() => setView(name)}
              >
                {name}
              </button>
            ))}
          </div>
          <TextField
            id="music-filter"
            label="Filter music"
            kind="search"
            value={text}
            onChange={setText}
          />
        </>
      )}
      {result?.error && <p role="alert">Music error: {result.error}</p>}
      {result && !result.error && tracks.length === 0 && (
        <p>{text.trim() ? 'No matches.' : 'No music in your library yet.'}</p>
      )}
      {album ? (
        <>
          <p>{[album.artist, album.year].filter(Boolean).join(' · ')}</p>
          <TrackList label={album.title} tracks={album.tracks} />
        </>
      ) : group ? (
        <AlbumGrid albums={group.albums} onOpen={a => setAlbumId(a.id)} />
      ) : view === 'Albums' ? (
        <AlbumGrid albums={allAlbums} onOpen={a => setAlbumId(a.id)} />
      ) : view === 'Artists' ? (
        <ul className="track-list" aria-label="Artists">
          {artistGroups.map(a => (
            <li key={a.name}>
              <button
                data-nav-id={'artist-' + a.name}
                onClick={() => setArtist(a.name)}
              >
                <strong>{a.name}</strong>
                <span>
                  {a.albums.length} {a.albums.length === 1 ? 'album' : 'albums'}
                </span>
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <TrackList label="Tracks" tracks={tracks} />
      )}
      <p className="music-attribution">
        Album years and artwork may come from MusicBrainz and the Cover Art
        Archive.
      </p>
      <Announcer {...favourites.notice} />
      <Announcer
        id={result ? tracks.length : -1}
        message={result && !result.error ? count : ''}
      />
    </div>
  );
}

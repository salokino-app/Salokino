import { useState } from 'react';
import { Announcer } from '../Announcer';
import { onShare } from '../api/downloads';
import type { MediaRef } from '../api/lists';
import type { Track } from '../api/music';
import { queueAdd, queuePlayItems } from '../api/queue';
import { DownloadButton } from '../downloads/DownloadButton';
import { AddToPlaylist } from '../lists/AddToPlaylist';
import { FavouriteButton } from '../lists/FavouriteButton';
import { useFavourites } from '../lists/useFavourites';
import { formatTime } from '../player/format';

/** Tracks of a list: Enter plays the list from there, or queues one track. */
export function TrackList({
  tracks,
  label,
}: {
  tracks: Track[];
  label: string;
}) {
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const announce = (message: string) =>
    setNotice(n => ({ id: n.id + 1, message }));
  const favourites = useFavourites();
  const [adding, setAdding] = useState<{ media: MediaRef; title: string }>();
  const run = (action: Promise<unknown>, done: string) =>
    void action.then(
      () => announce(done),
      (reason: unknown) => announce(String(reason)),
    );
  return (
    <>
      <ul className="track-list" aria-label={label}>
        {tracks.map((track, index) => (
          <li key={track.id} className="track-row">
            <button
              data-nav-id={'track-' + track.id}
              disabled={!track.available}
              onClick={() =>
                run(
                  queuePlayItems(
                    'track',
                    tracks.map(t => t.id),
                    index,
                  ),
                  `Playing ${track.title}.`,
                )
              }
            >
              <span>{track.number ?? ''}</span>
              <strong>{track.title}</strong>
              <span>{track.artist}</span>
              <span>
                {track.durationMs ? formatTime(track.durationMs / 1000) : ''}
              </span>
              {track.explicit && <span>Explicit</span>}
              {!track.available && <span>Unavailable</span>}
            </button>
            <button
              data-nav-id={'queue-track-' + track.id}
              aria-label={`Add ${track.title} to the queue`}
              onClick={() =>
                run(
                  queueAdd('track', track.id),
                  `${track.title} added to the queue.`,
                )
              }
            >
              Add to queue
            </button>
            <FavouriteButton
              favourites={favourites}
              media={{ mediaKind: 'track', mediaId: track.id }}
              name={track.title}
            />
            <button
              data-nav-id={'playlist-track-' + track.id}
              aria-label={`Add ${track.title} to a playlist`}
              onClick={() =>
                setAdding({
                  media: { mediaKind: 'track', mediaId: track.id },
                  title: track.title,
                })
              }
            >
              Add to a playlist
            </button>
            {onShare(track.path) && (
              <DownloadButton
                navId={'download-track-' + track.id}
                media={{ mediaKind: 'track', mediaId: track.id }}
                name={track.title}
                announce={announce}
              />
            )}
          </li>
        ))}
      </ul>
      {adding && (
        <AddToPlaylist
          {...adding}
          onClose={() => setAdding(undefined)}
          onAdded={favourites.announce}
          onFail={favourites.fail}
        />
      )}
      <Announcer {...notice} />
      <Announcer {...favourites.notice} />
    </>
  );
}

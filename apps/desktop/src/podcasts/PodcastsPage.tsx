import { useEffect, useState } from 'react';
import { Announcer } from '../Announcer';
import {
  podcastEpisodes,
  podcastList,
  type Episode,
  type Podcast,
} from '../api/podcasts';
import type { MediaRef } from '../api/lists';
import { queueAdd, queuePlayItems } from '../api/queue';
import { DownloadButton } from '../downloads/DownloadButton';
import { AddToPlaylist } from '../lists/AddToPlaylist';
import { FavouriteButton } from '../lists/FavouriteButton';
import { useFavourites } from '../lists/useFavourites';
import { Cover } from '../music/Cover';
import { NowPlaying } from '../music/NowPlaying';
import { BACK_KEYS } from '../nav/spatial';
import { formatTime } from '../player/format';
import '../music/music.css';

export function PodcastsPage() {
  const [shows, setShows] = useState<Podcast[]>();
  const [open, setOpen] = useState<number | null>(null);
  const [episodes, setEpisodes] = useState<Episode[]>();
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const announce = (message: string) =>
    setNotice(n => ({ id: n.id + 1, message }));
  const favourites = useFavourites();
  const [adding, setAdding] = useState<{ media: MediaRef; title: string }>();
  const show = shows?.find(s => s.id === open);

  useEffect(() => {
    let active = true;
    podcastList()
      .then(next => {
        if (active) setShows(next ?? []);
      })
      .catch((reason: unknown) => {
        if (active) {
          setShows([]);
          setNotice(n => ({ id: n.id + 1, message: String(reason) }));
        }
      });
    return () => {
      active = false;
    };
  }, []);

  useEffect(() => {
    if (open === null) return;
    let active = true;
    podcastEpisodes(open)
      .then(next => {
        if (active) setEpisodes(next ?? []);
      })
      .catch(() => {
        if (active) setEpisodes([]);
      });
    return () => {
      active = false;
    };
  }, [open]);

  function close() {
    setOpen(null);
    setEpisodes(undefined);
  }

  const play = (action: Promise<unknown>, done: string) =>
    void action.then(
      () => announce(done),
      (reason: unknown) => announce(String(reason)),
    );

  return (
    <div
      onKeyDown={event => {
        const inDialog = (event.target as HTMLElement).closest('dialog');
        if (
          show &&
          !inDialog &&
          BACK_KEYS.includes(event.key) &&
          !event.repeat
        ) {
          event.preventDefault();
          close();
        }
      }}
    >
      <h1>{show?.title ?? 'Podcasts'}</h1>
      <NowPlaying />
      {show ? (
        <>
          <div className="filters">
            <button data-nav-id="podcast-back" onClick={close}>
              Back
            </button>
            <FavouriteButton
              favourites={favourites}
              media={{ mediaKind: 'podcast', mediaId: show.id }}
              name={show.title}
            />
          </div>
          <p>
            {[show.author, show.explicit && 'Explicit']
              .filter(Boolean)
              .join(' · ')}
          </p>
          <p>{show.overview}</p>
          {show.lastError && <p>Showing saved episodes. {show.lastError}</p>}
          {episodes?.length === 0 && <p>No episodes.</p>}
          <ul className="track-list" aria-label="Episodes">
            {episodes?.map(episode => (
              <li key={episode.id} className="track-row">
                <button
                  data-nav-id={'episode-' + episode.id}
                  disabled={!episode.available}
                  onClick={() =>
                    play(
                      queuePlayItems('podcast_episode', [episode.id], 0),
                      `Playing ${episode.title}.`,
                    )
                  }
                >
                  <strong>{episode.title}</strong>
                  <span>{episode.publishedAt?.slice(0, 10)}</span>
                  <span>
                    {episode.durationMs
                      ? formatTime(episode.durationMs / 1000)
                      : ''}
                  </span>
                  {episode.explicit && <span>Explicit</span>}
                  {!episode.available && <span>Unavailable</span>}
                </button>
                <button
                  data-nav-id={'queue-episode-' + episode.id}
                  aria-label={`Add ${episode.title} to the queue`}
                  disabled={!episode.available}
                  onClick={() =>
                    play(
                      queueAdd('podcast_episode', episode.id),
                      `${episode.title} added to the queue.`,
                    )
                  }
                >
                  Add to queue
                </button>
                {episode.available && (
                  <DownloadButton
                    navId={'download-episode-' + episode.id}
                    media={{
                      mediaKind: 'podcast_episode',
                      mediaId: episode.id,
                    }}
                    name={episode.title}
                    announce={announce}
                  />
                )}
                <FavouriteButton
                  favourites={favourites}
                  media={{
                    mediaKind: 'podcast_episode',
                    mediaId: episode.id,
                  }}
                  name={episode.title}
                />
                <button
                  data-nav-id={'playlist-episode-' + episode.id}
                  aria-label={`Add ${episode.title} to a playlist`}
                  onClick={() =>
                    setAdding({
                      media: {
                        mediaKind: 'podcast_episode',
                        mediaId: episode.id,
                      },
                      title: episode.title,
                    })
                  }
                >
                  Add to a playlist
                </button>
              </li>
            ))}
          </ul>
        </>
      ) : (
        <>
          {shows?.length === 0 && (
            <p>No subscriptions yet. An admin adds them under Settings.</p>
          )}
          <div className="poster-grid">
            {shows?.map(podcast => (
              <button
                className="poster-tile"
                key={podcast.id}
                data-nav-id={'podcast-' + podcast.id}
                onClick={() => setOpen(podcast.id)}
              >
                <Cover imageKey={podcast.coverKey} name={podcast.title} />
                <strong>{podcast.title}</strong>
                {podcast.explicit && (
                  <span className="poster-tile__status">Explicit</span>
                )}
              </button>
            ))}
          </div>
        </>
      )}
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
    </div>
  );
}

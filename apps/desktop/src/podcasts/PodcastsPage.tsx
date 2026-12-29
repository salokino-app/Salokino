import { useEffect, useState } from 'react';
import { Announcer } from '../Announcer';
import {
  podcastEpisodes,
  podcastList,
  podcastRefresh,
  podcastSubscribe,
  podcastUnsubscribe,
  type Episode,
  type Podcast,
} from '../api/podcasts';
import { queueAdd, queuePlayItems } from '../api/queue';
import { TextField } from '../input/TextField';
import { Cover } from '../music/Cover';
import { NowPlaying } from '../music/NowPlaying';
import { BACK_KEYS } from '../nav/spatial';
import { formatTime } from '../player/format';
import '../music/music.css';

export function PodcastsPage() {
  const [listing, setListing] = useState<{
    shows: Podcast[];
    revision: number;
  }>();
  const [open, setOpen] = useState<number | null>(null);
  const [loaded, setLoaded] = useState<{
    items: Episode[];
    revision: number;
  }>();
  const [address, setAddress] = useState('');
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [revision, setRevision] = useState(0);
  const [notice, setNotice] = useState({ id: 0, message: '' });
  const announce = (message: string) =>
    setNotice(n => ({ id: n.id + 1, message }));
  const shows = listing?.shows;
  const episodes = loaded?.items ?? [];
  const show = shows?.find(s => s.id === open);

  useEffect(() => {
    let active = true;
    podcastList()
      .then(next => {
        if (active) setListing({ shows: next ?? [], revision });
      })
      .catch((reason: unknown) => {
        if (active) {
          setListing({ shows: [], revision });
          setNotice(n => ({ id: n.id + 1, message: String(reason) }));
        }
      });
    return () => {
      active = false;
    };
  }, [revision]);

  useEffect(() => {
    if (open === null) return;
    let active = true;
    podcastEpisodes(open)
      .then(next => {
        if (active) setLoaded({ items: next ?? [], revision });
      })
      .catch(() => {
        if (active) setLoaded({ items: [], revision });
      });
    return () => {
      active = false;
    };
  }, [open, revision]);

  /** Runs a network or library action, then reads the listings again. */
  function run(action: () => Promise<unknown>, done: string) {
    if (busy) return;
    setBusy(true);
    action()
      .then(
        () => announce(done),
        (reason: unknown) => announce(String(reason)),
      )
      .finally(() => {
        setBusy(false);
        setRevision(n => n + 1);
      });
  }

  function close() {
    setOpen(null);
    setLoaded(undefined);
    setConfirming(false);
  }

  const play = (action: Promise<unknown>, done: string) =>
    void action.then(
      () => announce(done),
      (reason: unknown) => announce(String(reason)),
    );

  return (
    <div
      onKeyDown={event => {
        if (show && BACK_KEYS.includes(event.key) && !event.repeat) {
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
            <button
              data-nav-id="podcast-refresh"
              aria-disabled={busy}
              onClick={() =>
                run(() => podcastRefresh(show.id), 'Episodes updated.')
              }
            >
              Refresh
            </button>
            <button
              data-nav-id="podcast-remove"
              onClick={() => {
                if (!confirming) {
                  setConfirming(true);
                  announce('Press again to remove this subscription.');
                  return;
                }
                run(
                  () => podcastUnsubscribe(show.id),
                  `${show.title} removed.`,
                );
                close();
              }}
            >
              {confirming ? 'Confirm removal' : 'Remove subscription'}
            </button>
          </div>
          <p>
            {[show.author, show.explicit && 'Explicit']
              .filter(Boolean)
              .join(' · ')}
          </p>
          <p>{show.overview}</p>
          {show.lastError && <p>Showing saved episodes. {show.lastError}</p>}
          {episodes.length === 0 && <p>No episodes.</p>}
          <ul className="track-list" aria-label="Episodes">
            {episodes.map(episode => (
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
              </li>
            ))}
          </ul>
        </>
      ) : (
        <>
          <TextField
            id="podcast-address"
            label="Feed address"
            value={address}
            onChange={setAddress}
          />
          <button
            data-nav-id="podcast-add"
            aria-disabled={busy}
            onClick={() =>
              run(async () => {
                await podcastSubscribe(address);
                setAddress('');
              }, 'Subscribed.')
            }
          >
            Subscribe
          </button>
          {shows?.length === 0 && <p>No subscriptions yet.</p>}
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
      {busy && <p>Contacting the feed…</p>}
      <Announcer {...notice} />
    </div>
  );
}

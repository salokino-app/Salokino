import { useState } from 'react';
import { Announcer } from '../Announcer';
import { playerSeek, playerStop, playerTogglePause } from '../api/player';
import {
  queueMove,
  queueNext,
  queuePrevious,
  queueRemove,
  queueSetRepeat,
  queueSetShuffle,
  queueStart,
  type Repeat,
} from '../api/queue';
import { formatTime } from '../player/format';
import { SHORT_SEEK } from '../player/keys';
import { usePlayback } from './usePlayback';
import { Lyrics } from './Lyrics';
import { useQueue } from './useQueue';
import './music.css';

const nextRepeat: Record<Repeat, Repeat> = {
  off: 'all',
  all: 'one',
  one: 'off',
};

/** Transport controls and the upcoming entries; nothing while both are empty. */
export function NowPlaying() {
  const { queue, notice } = useQueue();
  const { paused, position, duration } = usePlayback();
  const [error, setError] = useState({ id: 0, message: '' });
  const run = (action: Promise<unknown>) =>
    void action.catch((reason: unknown) =>
      setError(e => ({ id: e.id + 1, message: String(reason) })),
    );
  if (!queue || (!queue.current && queue.entries.length === 0))
    return <Announcer {...notice} />;
  const { current, entries, shuffle, repeat } = queue;
  return (
    <section className="now-playing" aria-label="Now playing">
      <h2>{current ? current.title : 'Queue'}</h2>
      {current && (
        <p>
          {current.subtitle} · {formatTime(position)} / {formatTime(duration)}
          {paused && ' · Paused'}
        </p>
      )}
      <div className="filters" role="group" aria-label="Playback controls">
        <button
          data-nav-id="queue-previous"
          onClick={() => run(queuePrevious())}
        >
          Previous
        </button>
        <button
          data-nav-id="queue-play"
          onClick={() => run(current ? playerTogglePause() : queueStart())}
        >
          {current && !paused ? 'Pause' : 'Play'}
        </button>
        <button data-nav-id="queue-next" onClick={() => run(queueNext())}>
          Next
        </button>
        {current && (
          <>
            <button
              data-nav-id="queue-back"
              onClick={() => run(playerSeek(-SHORT_SEEK))}
            >
              Back {SHORT_SEEK} seconds
            </button>
            <button
              data-nav-id="queue-forward"
              onClick={() => run(playerSeek(SHORT_SEEK))}
            >
              Forward {SHORT_SEEK} seconds
            </button>
            <button data-nav-id="queue-stop" onClick={() => run(playerStop())}>
              Stop
            </button>
          </>
        )}
        <button
          data-nav-id="queue-shuffle"
          aria-pressed={shuffle}
          onClick={() => run(queueSetShuffle(!shuffle))}
        >
          Shuffle: {shuffle ? 'on' : 'off'}
        </button>
        <button
          data-nav-id="queue-repeat"
          onClick={() => run(queueSetRepeat(nextRepeat[repeat]))}
        >
          Repeat: {repeat}
        </button>
      </div>
      {current?.mediaKind === 'track' && (
        <Lyrics trackId={current.mediaId} position={position} />
      )}
      {error.message && <p role="alert">{error.message}</p>}
      {entries.length > 0 && (
        <>
          <h3>Up next</h3>
          <ol className="track-list">
            {entries.map((entry, index) => (
              <li key={entry.entryId} className="queue-entry">
                <span>
                  {entry.title}
                  {entry.subtitle && ' · ' + entry.subtitle}
                  {!entry.available && ' · Unavailable'}
                </span>
                <button
                  data-nav-id={'up-' + entry.entryId}
                  aria-label={`Move ${entry.title} up`}
                  disabled={index === 0}
                  onClick={() => run(queueMove(entry.entryId, index - 1))}
                >
                  Up
                </button>
                <button
                  data-nav-id={'down-' + entry.entryId}
                  aria-label={`Move ${entry.title} down`}
                  disabled={index === entries.length - 1}
                  onClick={() => run(queueMove(entry.entryId, index + 1))}
                >
                  Down
                </button>
                <button
                  data-nav-id={'remove-' + entry.entryId}
                  aria-label={`Remove ${entry.title} from the queue`}
                  onClick={() => run(queueRemove(entry.entryId))}
                >
                  Remove
                </button>
              </li>
            ))}
          </ol>
        </>
      )}
      <Announcer
        id={current ? Number(current.entryId.slice('entry_'.length)) : 0}
        message={
          current ? `Now playing ${current.title} by ${current.subtitle}.` : ''
        }
      />
      <Announcer {...notice} />
      <Announcer {...error} />
    </section>
  );
}

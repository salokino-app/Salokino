import { useState } from 'react';
import { Announcer } from '../Announcer';
import type { Track } from '../api/music';
import { queueAdd, queuePlayItems } from '../api/queue';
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
          </li>
        ))}
      </ul>
      <Announcer {...notice} />
    </>
  );
}

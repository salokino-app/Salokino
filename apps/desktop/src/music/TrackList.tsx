import type { Track } from '../api/music';
import { formatTime } from '../player/format';

export function TrackList({
  tracks,
  label,
  onSelect,
}: {
  tracks: Track[];
  label: string;
  onSelect: (track: Track, index: number) => void;
}) {
  return (
    <ul className="track-list" aria-label={label}>
      {tracks.map((track, index) => (
        <li key={track.id}>
          <button
            data-nav-id={'track-' + track.id}
            disabled={!track.available}
            onClick={() => onSelect(track, index)}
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
        </li>
      ))}
    </ul>
  );
}

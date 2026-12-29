import { Announcer } from '../Announcer';
import type { Track } from '../api/music';
import { TrackList } from './TrackList';
import { useTracks } from './useTracks';
import './music.css';

/** Music matches of the global search page. */
export function MusicResults({
  text,
  revision,
  onSelect,
}: {
  text: string;
  revision: number;
  onSelect: (track: Track) => void;
}) {
  const tracks = useTracks(text, revision)?.tracks ?? [];
  if (tracks.length === 0) return null;
  return (
    <section aria-label="Music results">
      <h2>Music</h2>
      <TrackList label="Music results" tracks={tracks} onSelect={onSelect} />
      <Announcer
        id={tracks.length}
        message={`${tracks.length} music results`}
      />
    </section>
  );
}

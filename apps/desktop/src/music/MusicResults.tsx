import { Announcer } from '../Announcer';
import { TrackList } from './TrackList';
import { useTracks } from './useTracks';
import './music.css';

/** Music matches of the global search page. */
export function MusicResults({
  text,
  revision,
}: {
  text: string;
  revision: number;
}) {
  const tracks = useTracks(text, revision)?.tracks ?? [];
  if (tracks.length === 0) return null;
  return (
    <section aria-label="Music results">
      <h2>Music</h2>
      <TrackList label="Music results" tracks={tracks} />
      <Announcer
        id={tracks.length}
        message={`${tracks.length} music results`}
      />
    </section>
  );
}

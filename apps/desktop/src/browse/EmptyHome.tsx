import { useEffect, useState } from 'react';
import { musicTracks } from '../api/music';
import { podcastList } from '../api/podcasts';

/**
 * The Home heading when there is no film or episode to show: a library of
 * music or podcasts alone is not empty.
 */
export function EmptyHome({ onAddSource }: { onAddSource?: () => void }) {
  const [audio, setAudio] = useState<boolean>();
  useEffect(() => {
    let active = true;
    const held = (list: Promise<unknown[] | undefined>) =>
      list.then(
        items => !!items?.length,
        () => false,
      );
    void Promise.all([held(musicTracks()), held(podcastList())]).then(found => {
      if (active) setAudio(found.some(Boolean));
    });
    return () => {
      active = false;
    };
  }, []);

  if (audio === undefined) return <h1>Loading library…</h1>;
  if (audio)
    return (
      <>
        <h1>No films or series yet</h1>
        <p>Open Music or Podcasts to listen.</p>
      </>
    );
  return (
    <>
      <h1>Your library is empty</h1>
      {onAddSource && (
        <button data-nav-id="add-source" onClick={onAddSource}>
          Add a source
        </button>
      )}
    </>
  );
}

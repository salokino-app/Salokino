import { useEffect, useState } from 'react';
import { musicTracks, type Track } from '../api/music';

export function useTracks(text: string, revision: number) {
  const [result, setResult] = useState<{
    tracks: Track[];
    error: string;
    revision: number;
  } | null>(null);
  useEffect(() => {
    let active = true;
    musicTracks(text)
      .then(tracks => {
        if (active) setResult({ tracks: tracks ?? [], error: '', revision });
      })
      .catch((reason: unknown) => {
        if (active) setResult({ tracks: [], error: String(reason), revision });
      });
    return () => {
      active = false;
    };
  }, [text, revision]);
  return result;
}

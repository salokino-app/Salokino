import { useEffect, useState } from 'react';
import { downloadOfflineVideos, onDownloads } from '../api/downloads';

const none: ReadonlySet<string> = new Set();

/** The paths Rust lists as downloaded, read again when downloads change. */
export function useDownloaded() {
  const [paths, setPaths] = useState(none);
  useEffect(() => {
    let mounted = true;
    let request = 0;
    const read = () => {
      const current = ++request;
      downloadOfflineVideos()
        .then(next => {
          if (!mounted || current !== request) return;
          const found = new Set(next ?? []);
          // A transfer reports its progress often: keep the same set.
          setPaths(previous =>
            previous.size === found.size &&
            [...found].every(path => previous.has(path))
              ? previous
              : found,
          );
        })
        .catch(console.error);
    };
    read();
    const listener = onDownloads(read);
    listener.catch(() => {});
    return () => {
      mounted = false;
      void listener.then(stop => stop()).catch(() => {});
    };
  }, []);
  return paths;
}

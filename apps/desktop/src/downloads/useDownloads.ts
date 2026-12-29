import { useCallback, useEffect, useState } from 'react';
import { onDownloads, type Downloads } from '../api/downloads';

/** Reads the downloads again each time Rust says they changed. */
export function useDownloads(
  load: () => Promise<Downloads>,
  fail: (reason: unknown) => void,
) {
  const [downloads, setDownloads] = useState<Downloads>();
  const refresh = useCallback(() => {
    load()
      .then(next => setDownloads(next ?? undefined))
      .catch(fail);
  }, [load, fail]);

  useEffect(() => {
    refresh();
    const listener = onDownloads(refresh);
    listener.catch(() => {});
    return () => {
      void listener.then(stop => stop()).catch(() => {});
    };
  }, [refresh]);

  return { downloads, refresh };
}

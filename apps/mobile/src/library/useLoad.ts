import { useEffect, useState } from 'react';
import type { Call } from '../remote/api';

/**
 * Reads `path`, again whenever `version` changes, and drops the answers of
 * earlier reads, which may be about another profile or title.
 */
export function useLoad<T>(call: Call, path: string, version: string) {
  const [result, setResult] = useState<{
    data?: T;
    error?: string;
    /** Which read this answers. */
    version?: string;
  }>({});
  useEffect(() => {
    let stale = false;
    call<T>('GET', path).then(
      data => !stale && setResult({ data, version }),
      (error: Error) => !stale && setResult({ error: error.message, version }),
    );
    return () => {
      stale = true;
    };
  }, [call, path, version]);
  return result;
}

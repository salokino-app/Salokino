import { useEffect, useState } from 'react';
import {
  libraryBrowse,
  type BrowseItem,
  type BrowseQuery,
} from '../api/browse';

export function useBrowse(query: BrowseQuery | null, revision: number) {
  const [result, setResult] = useState<{
    query: BrowseQuery | null;
    revision: number;
    items: BrowseItem[];
    error: string;
  } | null>(null);
  useEffect(() => {
    if (!query) return;
    let active = true;
    libraryBrowse(query)
      .then(items => {
        if (active) setResult({ query, revision, items, error: '' });
      })
      .catch((reason: unknown) => {
        if (active)
          setResult({ query, revision, items: [], error: String(reason) });
      });
    return () => {
      active = false;
    };
  }, [query, revision]);
  return result?.query === query && result?.revision === revision
    ? result
    : null;
}

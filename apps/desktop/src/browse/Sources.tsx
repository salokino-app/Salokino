import { useCallback, useEffect, useState } from 'react';
import { Announcer } from '../Announcer';
import {
  extensionSourceList,
  extensionSources,
  type Source,
  type SourceItem,
} from '../api/extensions';
import { errorMessage } from '../api/secrets';
import { Picture } from './Widgets';

function Items({
  source,
  onPlay,
}: {
  source: Source;
  onPlay: (item: SourceItem) => void;
}) {
  const [items, setItems] = useState<SourceItem[] | null>(null);
  const [error, setError] = useState({ id: 0, message: '' });
  const load = useCallback(() => {
    extensionSourceList(source.id)
      .then(page => {
        setItems(page.items);
        setError(previous => ({ ...previous, message: '' }));
      })
      .catch((reason: unknown) =>
        setError(previous => ({
          id: previous.id + 1,
          message: errorMessage(reason),
        })),
      );
  }, [source.id]);
  useEffect(load, [load]);

  return (
    <section aria-label={source.name}>
      <h2>{source.name}</h2>
      {error.message && (
        <>
          <Announcer
            id={error.id}
            role="alert"
            className="settings__error"
            message={error.message}
          />
          <button type="button" onClick={load}>
            Retry {source.name}
          </button>
        </>
      )}
      {!error.message && !items && <p>Loading…</p>}
      {items?.length === 0 && <p>Nothing to show for this profile.</p>}
      <ul className="source-items">
        {items?.map(item => (
          <li key={item.id}>
            {item.artwork_url && (
              <Picture id={source.id} url={item.artwork_url} alt="" />
            )}
            <h3>
              {item.title}
              {item.year ? ` (${item.year})` : ''}
            </h3>
            <p>{item.description}</p>
            <button
              type="button"
              data-nav-id={`source-${source.id}-${item.id}`}
              aria-label={`Play ${item.title}`}
              onClick={() => onPlay(item)}
            >
              Play
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}

/** The catalogues of the installed content sources. */
export function Sources({
  onPlay,
}: {
  onPlay: (extension: string, item: SourceItem) => void;
}) {
  const [sources, setSources] = useState<Source[] | null>(null);
  const [error, setError] = useState('');
  useEffect(() => {
    extensionSources()
      .then(next => setSources(Array.isArray(next) ? next : []))
      .catch((reason: unknown) => setError(errorMessage(reason)));
  }, []);

  if (error) return <p role="alert">{error}</p>;
  if (!sources) return <p>Loading…</p>;
  if (sources.length === 0)
    return <p>No content source. An admin can add one under Settings.</p>;
  return sources.map(source => (
    <Items
      key={source.id}
      source={source}
      onPlay={item => onPlay(source.id, item)}
    />
  ));
}

import { useEffect, useState } from 'react';
import { cachedPoster, type BrowseItem } from '../api/browse';

export function Artwork({ item }: { item: BrowseItem }) {
  // Remounted when the poster changes, so the previous image is never shown.
  return <Poster key={item.posterPath ?? ''} item={item} />;
}

function Poster({ item }: { item: BrowseItem }) {
  const [url, setUrl] = useState('');
  useEffect(() => {
    let active = true;
    let objectUrl: string | undefined;
    if (item.posterPath) {
      cachedPoster(item.posterPath)
        .then(bytes => {
          if (!active) return;
          objectUrl = URL.createObjectURL(
            new Blob([bytes], { type: 'image/jpeg' }),
          );
          setUrl(objectUrl);
        })
        .catch(() => {});
    }
    return () => {
      active = false;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [item.posterPath]);
  return (
    <span className="artwork" aria-hidden="true">
      {url ? (
        <img src={url} alt="" onError={() => setUrl('')} />
      ) : (
        <span>{(item.series || item.title).slice(0, 1)}</span>
      )}
    </span>
  );
}

export function seriesTiles(items: BrowseItem[]) {
  const seen = new Set<string>();
  return items.filter(({ seriesId }) => {
    if (!seriesId || seen.has(seriesId)) return false;
    seen.add(seriesId);
    return true;
  });
}

export interface TileStatus {
  label: string;
  disabled?: boolean;
  /** Greyed out, but still opens: its source cannot be reached. */
  dimmed?: boolean;
}

export function Tiles({
  label,
  items,
  grid,
  hideHeading,
  series,
  onOpen,
  onFocus,
  onHeading,
  empty,
  status,
}: {
  label: string;
  items: BrowseItem[];
  grid?: boolean;
  hideHeading?: boolean;
  series?: boolean;
  onOpen: (item: BrowseItem) => void;
  onFocus?: (item: BrowseItem) => void;
  onHeading?: () => void;
  empty?: string;
  status?: (item: BrowseItem) => TileStatus | undefined;
}) {
  return (
    <section aria-label={label} className="shelf">
      {!hideHeading && (
        <h2>
          {onHeading ? (
            <button
              data-nav-id={label + '-heading'}
              data-label={label + ' ›'}
              onClick={onHeading}
            >
              {label} ›
            </button>
          ) : (
            label
          )}
        </h2>
      )}
      {items.length === 0 && <p>{empty ?? 'No matches.'}</p>}
      <div className={grid ? 'poster-grid' : 'poster-row'}>
        {items.map(item => {
          const state = status?.(item);
          return (
            <button
              className={
                state?.dimmed
                  ? 'poster-tile poster-tile--dimmed'
                  : 'poster-tile'
              }
              key={series ? item.seriesId : item.id}
              data-nav-id={label + '-' + (series ? item.seriesId : item.id)}
              disabled={state?.disabled}
              onFocus={() => onFocus?.(item)}
              onClick={() => onOpen(item)}
            >
              <Artwork item={item} />
              <strong>{series ? item.series : item.title}</strong>
              {state && (
                <span className="poster-tile__status">{state.label}</span>
              )}
            </button>
          );
        })}
      </div>
    </section>
  );
}

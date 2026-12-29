import { useRef } from 'react';
import type { BrowseItem, BrowseQuery } from '../api/browse';
import { useModalDialog } from '../nav/useModalDialog';

export type Show =
  | 'All'
  | 'Unwatched'
  | 'Watched'
  | 'In progress'
  | 'Downloaded';
export interface Filters extends BrowseQuery {
  show?: Show;
}

function Chip({
  name,
  value,
  options,
  onChange,
}: {
  name: string;
  value: string;
  options: [string, string][];
  onChange: (value: string) => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const dialog = useModalDialog(ref);
  return (
    <>
      <button
        data-nav-id={'filter-' + name}
        data-label={`${name}: ${options.find(([key]) => key === value)?.[1] ?? value}`}
        aria-haspopup="dialog"
        onClick={dialog.show}
      >
        {name}: {options.find(([key]) => key === value)?.[1] ?? value}
      </button>
      <dialog ref={ref} aria-label={name}>
        <h2>{name}</h2>
        {options.map(([key, title]) => (
          <button
            key={key}
            aria-pressed={key === value}
            onClick={() => {
              onChange(key);
              dialog.close();
            }}
          >
            {title}
          </button>
        ))}
      </dialog>
    </>
  );
}

export function FilterBar({
  value,
  items,
  onChange,
}: {
  value: Filters;
  items: BrowseItem[];
  onChange: (value: Filters) => void;
}) {
  const genres = [...new Set(items.flatMap(item => item.genres))].toSorted();
  const years = [
    ...new Set(items.flatMap(item => (item.year === null ? [] : [item.year]))),
  ].toSorted((a, b) => b - a);
  const sources = new Map(
    items.map(item => [String(item.sourceId), item.source]),
  );
  return (
    <div className="filters">
      <Chip
        name="Sort"
        value={value.sort ?? 'recent'}
        options={[
          ['recent', 'Recently added'],
          ['title', 'Title'],
          ['year', 'Year'],
        ]}
        onChange={sort => onChange({ ...value, sort: sort as Filters['sort'] })}
      />
      <Chip
        name="Genre"
        value={value.genre ?? ''}
        options={[['', 'All'], ...genres.map((g): [string, string] => [g, g])]}
        onChange={genre => onChange({ ...value, genre: genre || undefined })}
      />
      <Chip
        name="Year"
        value={String(value.year ?? '')}
        options={[
          ['', 'All'],
          ...years.map((y): [string, string] => [String(y), String(y)]),
        ]}
        onChange={year =>
          onChange({ ...value, year: year ? Number(year) : undefined })
        }
      />
      <Chip
        name="Show"
        value={value.show ?? 'All'}
        options={[
          'All',
          'Unwatched',
          'Watched',
          'In progress',
          'Downloaded',
        ].map(v => [v, v])}
        onChange={show => onChange({ ...value, show: show as Show })}
      />
      <Chip
        name="Source"
        value={String(value.sourceId ?? '')}
        options={[['', 'All'], ...sources]}
        onChange={id =>
          onChange({ ...value, sourceId: id ? Number(id) : undefined })
        }
      />
    </div>
  );
}

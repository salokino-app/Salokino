import { useState } from 'react';
import type { BrowseItem } from '../api/browse';
import { sameMedia, titleRef, fileRef, type ListItem } from '../api/lists';
import { Favourites } from './Favourites';
import { Playlists } from './Playlists';
import './lists.css';

const sections = ['Favourites', 'Playlists'] as const;

/** The profile's favourites and playlists. */
export function MyList({
  catalog,
  onOpen,
  onPlay,
}: {
  catalog: BrowseItem[];
  /** Shows the detail page of a film or a series. */
  onOpen: (item: BrowseItem) => void;
  onPlay: (item: { path: string; title: string }) => void;
}) {
  const [section, setSection] =
    useState<(typeof sections)[number]>('Favourites');
  const play = (item: ListItem) => {
    if (item.path) onPlay({ path: item.path, title: item.title ?? '' });
  };
  const open = (item: ListItem) => {
    const found = catalog.find(
      entry =>
        sameMedia(titleRef(entry), item) || sameMedia(fileRef(entry), item),
    );
    if (found && item.mediaKind !== 'episode') onOpen(found);
    else play(item);
  };
  return (
    <>
      <div className="filters" role="group" aria-label="My list sections">
        {sections.map(name => (
          <button
            key={name}
            data-nav-id={'list-' + name}
            aria-pressed={name === section}
            onClick={() => setSection(name)}
          >
            {name}
          </button>
        ))}
      </div>
      {section === 'Favourites' ? (
        <Favourites onOpen={open} />
      ) : (
        <Playlists onPlay={play} />
      )}
    </>
  );
}

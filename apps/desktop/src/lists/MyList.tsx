import { useState } from 'react';
import type { BrowseItem } from '../api/browse';
import {
  favouriteSet,
  favouritesList,
  fileRef,
  sameMedia,
  titleRef,
  watchlistList,
  watchlistSet,
  type ListItem,
  type MediaRef,
} from '../api/lists';
import { Playlists } from './Playlists';
import { TitleList } from './TitleList';
import './lists.css';

const sections = ['Watchlist', 'Favourites', 'Playlists'] as const;

const removeFavourite = (media: MediaRef) => favouriteSet(media, false);
const removeListed = (media: MediaRef) => watchlistSet(media, false);

/** The profile's watchlist, favourites and playlists. */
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
    useState<(typeof sections)[number]>('Watchlist');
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
      {section === 'Playlists' ? (
        <Playlists onPlay={play} />
      ) : (
        <TitleList
          key={section}
          name={section}
          load={section === 'Watchlist' ? watchlistList : favouritesList}
          remove={section === 'Watchlist' ? removeListed : removeFavourite}
          onOpen={open}
        />
      )}
    </>
  );
}

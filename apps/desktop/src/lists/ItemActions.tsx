import { useEffect, useState } from 'react';
import { Announcer } from '../Announcer';
import type { BrowseItem } from '../api/browse';
import { onShare } from '../api/downloads';
import { DownloadButton } from '../downloads/DownloadButton';
import {
  favouriteSet,
  favouritesList,
  fileRef,
  titleRef,
  watchlistList,
  watchlistSet,
} from '../api/lists';
import { AddToPlaylist } from './AddToPlaylist';
import { useNotice } from './useNotice';

/**
 * The list buttons of a detail page. `target` is the film or the episode that
 * "Add to a playlist" takes.
 */
export function ItemActions({
  item,
  target,
}: {
  item: BrowseItem;
  target: BrowseItem;
}) {
  const [favourite, setFavourite] = useState(false);
  const [listed, setListed] = useState(false);
  const [adding, setAdding] = useState(false);
  const { notice, announce, fail } = useNotice();
  const { mediaKind, mediaId } = titleRef(item);
  const name = item.series || item.title;

  useEffect(() => {
    let active = true;
    const holds = (all: { mediaKind: string; mediaId: number }[]) =>
      all.some(f => f.mediaKind === mediaKind && f.mediaId === mediaId);
    favouritesList()
      .then(all => active && setFavourite(holds(all)))
      .catch(fail);
    watchlistList()
      .then(all => active && setListed(holds(all)))
      .catch(fail);
    return () => {
      active = false;
    };
  }, [mediaKind, mediaId, fail]);

  const toggle = () =>
    favouriteSet({ mediaKind, mediaId }, !favourite)
      .then(() => {
        setFavourite(!favourite);
        announce(
          `${name} ${favourite ? 'removed from' : 'added to'} favourites.`,
        );
      })
      .catch(fail);

  const toggleListed = () =>
    watchlistSet({ mediaKind, mediaId }, !listed)
      .then(() => {
        setListed(!listed);
        announce(`${name} ${listed ? 'removed from' : 'added to'} watchlist.`);
      })
      .catch(fail);

  return (
    <>
      <button data-nav-id="watchlist" onClick={() => void toggleListed()}>
        {listed ? 'Remove from watchlist' : 'Add to watchlist'}
      </button>
      <button data-nav-id="favourite" onClick={() => void toggle()}>
        {favourite ? 'Remove from favourites' : 'Add to favourites'}
      </button>
      <button data-nav-id="add-to-playlist" onClick={() => setAdding(true)}>
        {item.seriesId
          ? `Add episode ${target.episode} to a playlist`
          : 'Add to a playlist'}
      </button>
      {onShare(target.path) && (
        <DownloadButton
          navId="download"
          label={
            item.seriesId ? `Download episode ${target.episode}` : undefined
          }
          media={fileRef(target)}
          name={target.title}
          announce={announce}
        />
      )}
      {adding && (
        <AddToPlaylist
          media={fileRef(target)}
          title={target.title}
          onClose={() => setAdding(false)}
          onAdded={announce}
          onFail={fail}
        />
      )}
      <Announcer {...notice} />
    </>
  );
}
